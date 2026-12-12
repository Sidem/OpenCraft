//! One townsperson (`townsfolk/mod.rs`): where their slot's activity puts them, the walk there, and how they are
//! drawn, eased so poses and turns glide.
//!
//! Invariants: [`Person::at`] is a pure function of the plan and the time, so co-op players agree; only the easing,
//! the step aside for the camera and the greeting are this machine's own.

use std::f32::consts::{PI, TAU};

use super::day::{doing, starts, Act, Doing, Mood, Resident, SLOT};
use super::ground::{Col, Ground};
use crate::math::{hash3, unit, IVec3, Vec3};
use crate::settlements::{Plot, Town};
use crate::TICK_RATE;

/// Walking pace (m/s), and a child's share more.
const PACE: f32 = 1.25;
const CHILD_PACE: f32 = 1.25;
/// Metres walked per cycle of two steps.
pub const STRIDE: f32 = 1.3;
/// Longest wait (s) before setting off in a new slot.
const DAWDLE: f32 = 14.0;
/// How far right of the middle of the way people keep (blocks), and over how many blocks from each end it fades.
const KEEP_RIGHT: f32 = 0.25;
const KEEP_FADE: f32 = 4.0;
/// Seats from the middle of a chat, a meal and a ring of playing children (blocks), and the ring's pace (rad/s).
const CHAT_GAP: f32 = 0.5;
const MEAL_GAP: f32 = 0.9;
const PLAY_RING: f32 = 1.15;
const PLAY_TURN: f32 = 1.7;
/// Seconds between the two in a chat taking turns to speak.
const SPEECH: f32 = 3.4;
/// Easing times (s) and the gap past which someone jumps instead.
const POS_TAU: f64 = 0.14;
const YAW_TAU: f64 = 0.2;
const POSE_TAU: f64 = 0.28;
const SNAP: f64 = 3.0;
/// How near (blocks) the camera's player is stepped round, and greeted; a greeting's length and how long until the
/// next (s).
const ROOM: f64 = 0.7;
const GREET: f64 = 5.0;
const WAVE: f64 = 1.9;
const WAVE_AGAIN: f64 = 40.0;

/// The poses an instance blends, in the order `townsfolk-shaders.ts` unpacks them.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pose {
    pub walk: f64,
    pub sit: f64,
    pub sleep: f64,
    pub carry: f64,
    pub eat: f64,
    pub talk: f64,
    pub wave: f64,
    pub listen: f64,
}

impl Pose {
    fn weights(&self) -> [f64; 8] {
        [self.walk, self.sit, self.sleep, self.carry, self.eat, self.talk, self.wave, self.listen]
    }

    /// Two floats of four weights, six bits each (exact in `f32`).
    pub fn pack(&self) -> [f32; 2] {
        let w = self.weights().map(|v| (v.clamp(0.0, 1.0) * 63.0).round());
        let four = |k: usize| (w[k] + w[k + 1] * 64.0 + w[k + 2] * 4096.0 + w[k + 3] * 262_144.0) as f32;
        [four(0), four(4)]
    }

    fn ease(&mut self, to: &Pose, k: f64) {
        let step = |a: &mut f64, b: f64| *a += (b - *a) * k;
        step(&mut self.walk, to.walk);
        step(&mut self.sit, to.sit);
        step(&mut self.sleep, to.sleep);
        step(&mut self.carry, to.carry);
        step(&mut self.eat, to.eat);
        step(&mut self.talk, to.talk);
        step(&mut self.wave, to.wave);
        step(&mut self.listen, to.listen);
    }
}

/// Where someone spends a slot: a point (blocks from the anchor's corner), the way they face, and what they do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stop {
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub doing: Doing,
}

impl Stop {
    fn col(&self) -> Col {
        (self.x.floor() as i32, self.z.floor() as i32)
    }
}

/// A person's slot: from the last stop to the next one.
#[derive(Clone, Debug)]
pub struct Plan {
    pub slot: u64,
    from: Stop,
    pub to: Stop,
    way: Vec<(f32, f32)>,
    length: f32,
    leave: f32,
    pace: f32,
}

/// Where and how a person is at a moment.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub act: Act,
    pub walking: bool,
    /// The pose of the activity (zero weights while walking, but for a load carried).
    pub pose: Pose,
}

/// How a person was last drawn.
#[derive(Clone, Copy, Debug)]
pub struct Drawn {
    pub pos: Vec3,
    pub yaw: f64,
    pub head: f64,
    pub phase: f64,
    pub pose: Pose,
    wave: f64,
    again: f64,
}

#[derive(Default)]
pub struct Person {
    pub plan: Option<Plan>,
    pub drawn: Option<Drawn>,
}

/// The part of `ground` the house on `plot` opens to, once someone can stand in it.
pub fn part_of(ground: &Ground, anchor: IVec3, plot: &Plot) -> Option<u16> {
    let (lo, hi) = plot.room(anchor);
    let col = |x: i32, z: i32| (x - anchor.x, z - anchor.z);
    let floor = plot.base as f32;
    (lo.z..=hi.z)
        .flat_map(|z| (lo.x..=hi.x).map(move |x| col(x, z)))
        .filter(|&c| ground.height(c).is_some_and(|y| (y - floor).abs() < 0.3))
        .find_map(|c| ground.part(c))
}

/// What the plans of people sharing a part of a town are made from.
pub struct Place<'a> {
    pub town: &'a Town,
    pub ground: &'a Ground,
    /// The connected part of the ground they live on, and everyone who does.
    pub part: u16,
    pub people: &'a [Resident],
    pub mood: Mood,
}

impl Place<'_> {
    fn rel(&self, c: IVec3) -> Col {
        (c.x - self.town.pos.x, c.z - self.town.pos.z)
    }

    /// Where person `i` spends slot `s`; `None` while their house can't be reached.
    pub fn stop(&self, i: usize, s: u64) -> Option<Stop> {
        let who = &self.people[i];
        let d = doing(self.people, i, s, &self.mood);
        self.place(d, s).or_else(|| self.home(who, d, s))
    }

    /// A shared or outdoor stop, or `None` for being at home (and when no ground fits).
    fn place(&self, d: Doing, s: u64) -> Option<Stop> {
        let pick = |salt: i32, n: u32| hash3(d.group, s as i32, salt, 33) % n;
        let turn = TAU * f32::from(d.seat) / f32::from(d.seats.max(1));
        let mid = |c: Col| (c.0 as f32 + 0.5, c.1 as f32 + 0.5);
        let ring = |c: Col, r: f32, a: f32| {
            let (x, z) = mid(c);
            Stop { x: x + r * a.cos(), z: z + r * a.sin(), yaw: a + PI, doing: d }
        };
        match d.act {
            Act::Sleep | Act::Home => None,
            Act::Meal => {
                // Tables ring the depot, the first few nearest.
                let (k, lap) = (d.group % 6, d.group / 6);
                let a = TAU * (k as f32 + 0.5 * lap as f32) / 6.0 + 0.5;
                let r = 5.5 + 3.0 * lap as f32;
                let c = self.ground.near(((a.cos() * r) as i32, (a.sin() * r) as i32), self.part, 5, true)?;
                Some(ring(c, MEAL_GAP, turn + a))
            }
            Act::Errand => {
                let a = TAU * pick(1, 64) as f32 / 64.0;
                let c = self.ground.near(
                    ((a.cos() * 3.4).round() as i32, (a.sin() * 3.4).round() as i32),
                    self.part,
                    3,
                    false,
                )?;
                let (x, z) = mid(c);
                Some(Stop { x, z, yaw: (-z).atan2(-x), doing: d })
            }
            Act::Chat | Act::Stroll | Act::Play => {
                // Somewhere in front of a neighbour's door.
                let plot = &self.town.plots[self.people[pick(2, self.people.len() as u32) as usize].plot as usize];
                let (step, out) = plot.doorstep(self.town.pos);
                let c = self.rel(step);
                let c = (c.0 + out.x * 2 + pick(3, 5) as i32 - 2, c.1 + out.z * 2 + pick(4, 5) as i32 - 2);
                let c = self.ground.near(c, self.part, 5, d.act != Act::Stroll)?;
                let a = TAU * pick(5, 64) as f32 / 64.0;
                Some(match d.act {
                    Act::Chat => ring(c, CHAT_GAP, turn + a),
                    Act::Play => ring(c, PLAY_RING, turn + a),
                    _ => Stop { yaw: a, ..ring(c, 0.0, a) },
                })
            }
        }
    }

    /// A spot in their own house: their bed at night, anywhere on the floor otherwise.
    fn home(&self, who: &Resident, d: Doing, s: u64) -> Option<Stop> {
        let plot = &self.town.plots[who.plot as usize];
        let (lo, hi) = plot.room(self.town.pos);
        let floor = plot.base as f32;
        let d = if d.act == Act::Sleep { d } else { Doing { act: Act::Home, group: who.seed, seat: 0, seats: 1 } };
        let level = |c: &Col| {
            self.ground.part(*c) == Some(self.part) && self.ground.height(*c).is_some_and(|y| (y - floor).abs() < 0.3)
        };
        if d.act == Act::Sleep {
            // Side by side, heads to the same wall, clear of the chimney in the corner.
            let x = lo.x + (i32::from(who.bed) + i32::from(hi.x - lo.x > 2)).min(hi.x - lo.x);
            let c = self.rel(IVec3::new(x, plot.base, (lo.z + hi.z) / 2));
            if level(&c) {
                return Some(Stop { x: c.0 as f32 + 0.5, z: c.1 as f32 + 0.85, yaw: PI / 2.0, doing: d });
            }
        }
        let cells: Vec<Col> = (lo.z..=hi.z)
            .flat_map(|z| (lo.x..=hi.x).map(move |x| IVec3::new(x, plot.base, z)))
            .map(|c| self.rel(c))
            .filter(level)
            .collect();
        let n = cells.len();
        let roll = hash3(who.seed, s as i32, 5, 12);
        // The house's people share one offset, so nobody picks another's cell.
        let shared = hash3(self.mood.seed, i32::from(who.plot), s as i32, 13) as usize;
        let c = *cells.get((shared + who.bed as usize * (n / 3).max(1)) % n.max(1))?;
        let yaw = TAU * unit(roll) as f32;
        Some(Stop { x: c.0 as f32 + 0.5, z: c.1 as f32 + 0.5, yaw, doing: d })
    }

    /// Person `i`'s plan for slot `s`, setting off from where `before` left them.
    pub fn plan(&self, i: usize, s: u64, before: Option<&Plan>) -> Option<Plan> {
        let kept = before.filter(|p| p.slot + 1 == s).map(|p| p.to);
        let from = kept.or_else(|| self.stop(i, s.saturating_sub(1)))?;
        let who = &self.people[i];
        let mut to = self.stop(i, s)?;
        // From seat to seat through the middle of their columns, so nobody brushes a wall.
        let mut way = vec![(from.x, from.z)];
        match self.ground.route(from.col(), to.col()) {
            Some(route) => way.extend(route),
            // Cut off from there for now: stay put.
            None => to = Stop { doing: Doing { act: Act::Home, ..to.doing }, ..from },
        }
        way.push((to.x, to.z));
        let length = way.windows(2).map(|w| dist(w[0], w[1])).sum();
        let leave = unit(hash3(who.seed, s as i32, 3, 21)) as f32 * DAWDLE;
        let pace = PACE * if who.child { CHILD_PACE } else { 0.92 + 0.16 * unit(who.seed) as f32 };
        let time = SLOT as f32 / TICK_RATE as f32 - leave - 4.0;
        Some(Plan { slot: s, from, to, way, length, leave, pace: pace.max(length / time) })
    }
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

impl Plan {
    /// Where the person is at `time` (seconds of core time).
    pub fn at(&self, time: f64) -> Moment {
        let t = (time - starts(self.slot)) as f32 - self.leave;
        let gone = t * self.pace;
        if t <= 0.0 {
            return self.from.still(time);
        }
        if gone >= self.length {
            return self.to.still(time);
        }
        let mut left = gone;
        let mut leg = (self.way[0], self.way[0]);
        for w in self.way.windows(2) {
            leg = (w[0], w[1]);
            let d = dist(w[0], w[1]);
            if left <= d {
                break;
            }
            left -= d;
        }
        let (a, b) = leg;
        let d = dist(a, b).max(0.001);
        let (dx, dz) = ((b.0 - a.0) / d, (b.1 - a.1) / d);
        let side = KEEP_RIGHT * (gone.min(self.length - gone) / KEEP_FADE).min(1.0);
        // Back from an errand with a load of it.
        let carry = f64::from(u8::from(self.from.doing.act == Act::Errand));
        Moment {
            x: a.0 + dx * left - dz * side,
            z: a.1 + dz * left + dx * side,
            yaw: dz.atan2(dx),
            act: self.to.doing.act,
            walking: true,
            pose: Pose { carry, ..Pose::default() },
        }
    }
}

impl Stop {
    /// The person staying here at `time`.
    fn still(&self, time: f64) -> Moment {
        let mut m = Moment {
            x: self.x,
            z: self.z,
            yaw: self.yaw,
            act: self.doing.act,
            walking: false,
            pose: pose_of(&self.doing, time),
        };
        if self.doing.act == Act::Play {
            // Round the ring's middle, which lies ahead of the seat.
            let (cx, cz) = (self.x + PLAY_RING * self.yaw.cos(), self.z + PLAY_RING * self.yaw.sin());
            let a = self.yaw + PI + ((time * f64::from(PLAY_TURN)) % f64::from(TAU)) as f32;
            (m.x, m.z) = (cx + PLAY_RING * a.cos(), cz + PLAY_RING * a.sin());
            (m.yaw, m.walking) = (a + PI / 2.0, true);
        }
        m
    }
}

fn pose_of(d: &Doing, time: f64) -> Pose {
    let mut p = Pose::default();
    match d.act {
        Act::Sleep => p.sleep = 1.0,
        Act::Meal => (p.sit, p.eat) = (1.0, 1.0),
        Act::Chat => {
            let turn = (time / f64::from(SPEECH) + unit(d.group) * 8.0) as u64 + u64::from(d.seat);
            (p.talk, p.listen) = if turn.is_multiple_of(2) { (1.0, 0.0) } else { (0.0, 1.0) };
        }
        // An evening at home is spent sitting on the floor.
        Act::Home => p.sit = f64::from(u8::from(!d.group.is_multiple_of(3))),
        Act::Errand | Act::Stroll | Act::Play => {}
    }
    p
}

impl Person {
    /// Eases the drawn person toward `m`, with feet at `floor`, over `dt` seconds, minding the camera's player whose
    /// feet are at `player`.
    pub fn ease(&mut self, m: &Moment, pos: Vec3, player: Vec3, dt: f64) -> &Drawn {
        let yaw = f64::from(m.yaw);
        let target = Pose { walk: f64::from(u8::from(m.walking)), ..m.pose };
        let fresh = Drawn { pos, yaw, head: 0.0, phase: 0.0, pose: target, wave: 0.0, again: 0.0 };
        let d = self.drawn.get_or_insert(fresh);
        if (d.pos - pos).length() > SNAP {
            *d = Drawn { phase: d.phase, ..fresh };
        }
        // Step aside for the player.
        let mut aim = pos;
        let (dx, dz) = (pos.x - player.x, pos.z - player.z);
        let gap = (dx * dx + dz * dz).sqrt();
        let near = (pos.y - player.y).abs() < 2.0;
        if near && gap < ROOM && m.act != Act::Sleep {
            let k = if gap > 0.05 { ROOM / gap - 1.0 } else { 0.0 };
            aim += Vec3::new(dx * k, 0.0, dz * k);
        }
        let before = d.pos;
        d.pos = d.pos + (aim - d.pos) * blend(dt, POS_TAU);
        let walked = ((d.pos.x - before.x).powi(2) + (d.pos.z - before.z).powi(2)).sqrt();
        d.phase = (d.phase + walked / f64::from(STRIDE)).fract();
        d.yaw = wrap(d.yaw + wrap(yaw - d.yaw) * blend(dt, YAW_TAU));

        // Look at the player, and wave once when they come by.
        let awake = m.act != Act::Sleep;
        let side = wrap((-dz).atan2(-dx) - d.yaw);
        let sees = near && awake && gap < GREET && side.abs() < 1.9;
        let head = if sees { side.clamp(-1.1, 1.1) } else { 0.0 };
        d.head += (head - d.head) * blend(dt, YAW_TAU);
        d.again -= dt;
        d.wave -= dt;
        if sees && d.again <= 0.0 && target.carry + target.eat < 0.5 {
            (d.wave, d.again) = (WAVE, WAVE_AGAIN);
        }
        let wave = f64::from(u8::from(d.wave > 0.0));
        let talk = target.talk * (1.0 - wave);
        d.pose.ease(&Pose { wave, talk, ..target }, blend(dt, POSE_TAU));
        d
    }
}

/// Share of the remaining gap closed in `dt` seconds by easing with time constant `tau`.
fn blend(dt: f64, tau: f64) -> f64 {
    1.0 - (-dt / tau).exp()
}

/// `a` wrapped into `-π..π`.
fn wrap(a: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

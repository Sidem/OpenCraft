//! Townsfolk: the people who live in towns the player founded (`settlements/`), presentation only. They arrive with
//! each finished house, walk the streets by day, chat, eat together when the depot holds food, and sleep at home.
//!
//! - `day.rs`: who lives where and what they do when, purely from the town, the person and the clock.
//! - `ground.rs`: where they can walk, read from the world now and then, and the routes across it.
//! - `person.rs`: a person's stops, the walk between them, and the easing and poses of what is drawn.
//! - `looks.rs`: skin, hair and each town kind's clothes.
//!
//! Invariants: never read by the core, nothing saved, so saves and the co-op state hash don't know them; with the
//! same world loaded every co-op player sees the same people in the same places. Only towns near the camera have any.
//! Instance layout ([`FOLK_FLOATS`] a person, read by `web/src/render/townsfolk.ts`): `[x, y, z, yaw | walk + sit*64 +
//! sleep*4096 + carry*262144, the same for eat, talk, wave and listen, leg phase, head turn | coat, legs and accent as
//! 0xRRGGBB, look flags (`Look::flags`) | size, light byte, a number of their own 0..1, 1 for a child]`.

use crate::daytime::DAY_TICKS;
use crate::food::FOODS;
use crate::math::{hash2, unit, IVec3, Vec3};
use crate::settlements::Town;
use crate::sim::Sim;
use crate::weather::{Kind, Reading};
use crate::TICK_RATE;

use day::{residents, slot_of, Mood, Resident};
use ground::{Flood, Ground};
use person::{part_of, Person, Place};

mod day;
mod ground;
mod looks;
mod person;
#[cfg(test)]
mod tests;

/// Floats per person in [`Townsfolk::pack`].
pub const FOLK_FLOATS: usize = 16;
/// How far (blocks) people are drawn, and the most at once.
pub const FOLK_RADIUS: f64 = 80.0;
pub const MAX_SHOWN: usize = 64;
/// Columns the ground's flood spreads over a frame, and seconds between two floods.
const FLOOD_BUDGET: usize = 220;
const FLOOD_EVERY: f64 = 4.0;
/// Plans made a frame: a route across a town costs a fraction of a millisecond.
const PLANS_A_FRAME: usize = 2;
/// Eyes over feet, to find where the camera's player stands.
const EYE: f64 = 1.62;
const CHILD_SIZE: f32 = 0.68;

/// One town near the camera.
struct View {
    pos: IVec3,
    ground: Option<Ground>,
    flood: Option<Flood>,
    next_flood: f64,
    /// The most plots seen finished: a house under repair keeps its people.
    done: usize,
    people: Vec<Resident>,
    /// The part of the ground each lives on; `None` while their house can't be walked out of.
    parts: Vec<Option<u16>>,
    persons: Vec<Person>,
}

/// The people of every town near the camera, as last drawn.
#[derive(Default)]
pub(crate) struct Townsfolk {
    views: Vec<View>,
    last_time: Option<f64>,
}

impl Townsfolk {
    /// Moves the people of towns near `eye` to render time `time` (seconds) and packs them (`FOLK_FLOATS` each).
    pub(crate) fn pack(&mut self, sim: &mut Sim, eye: Vec3, time: f64) -> Vec<f32> {
        let dt = self.last_time.map_or(0.0, |t| (time - t).clamp(0.0, 0.25));
        self.last_time = Some(time);
        let reach = FOLK_RADIUS + f64::from(ground::REACH);
        let near = |t: &Town| !t.dormant && t.built > 0 && (t.pos.as_vec3() - eye).length() < reach;
        self.views.retain(|v| sim.settlements.towns.iter().any(|t| t.pos == v.pos && near(t)));
        let mut out = Vec::new();
        let mut plans = PLANS_A_FRAME;
        for i in 0..sim.settlements.towns.len() {
            if !near(&sim.settlements.towns[i]) {
                continue;
            }
            let pos = sim.settlements.towns[i].pos;
            let k = self.views.iter().position(|v| v.pos == pos).unwrap_or_else(|| {
                self.views.push(View::new(pos));
                self.views.len() - 1
            });
            self.views[k].survey(sim, i, time);
            self.views[k].pack(sim, i, (eye, time, dt), &mut plans, &mut out);
        }
        out
    }
}

impl View {
    fn new(pos: IVec3) -> View {
        View {
            pos,
            ground: None,
            flood: None,
            next_flood: 0.0,
            done: 0,
            people: Vec::new(),
            parts: Vec::new(),
            persons: Vec::new(),
        }
    }

    /// Who lives in town `i` now, and where they can walk.
    fn survey(&mut self, sim: &Sim, i: usize, time: f64) {
        let t = &sim.settlements.towns[i];
        self.done = self.done.max(t.cursor as usize).min(t.plots.len());
        let people = residents(&t.plots[..self.done], town_seed(t));
        self.persons.resize_with(people.len(), Person::default);
        self.people = people;
        if self.flood.is_none() && (time >= self.next_flood || self.next_flood - time > FLOOD_EVERY) {
            let steps: Vec<IVec3> = t.plots[..self.done].iter().map(|p| p.doorstep(t.pos).0).collect();
            self.flood = Some(Flood::new(&sim.world, &sim.factory, t.pos, &steps));
            self.next_flood = time + FLOOD_EVERY;
        }
        if self.flood.as_mut().is_some_and(|f| f.run(&sim.world, &sim.factory, FLOOD_BUDGET)) {
            self.ground = self.flood.take().map(Flood::finish);
            self.parts.clear();
        }
        if let Some(ground) = self.ground.as_ref().filter(|_| self.parts.len() != self.people.len()) {
            self.parts = self.people.iter().map(|p| part_of(ground, t.pos, &t.plots[p.plot as usize])).collect();
        }
    }

    fn pack(
        &mut self,
        sim: &mut Sim,
        i: usize,
        (eye, time, dt): (Vec3, f64, f64),
        plans: &mut usize,
        out: &mut Vec<f32>,
    ) {
        let Some(ground) = &self.ground else { return };
        let slot = slot_of((time.max(0.0) * f64::from(TICK_RATE)) as u64);
        let anchor = self.pos.as_vec3();
        let player = eye - Vec3::new(0.0, EYE, 0.0);
        let mut mood = None;
        for (k, (who, person)) in self.people.iter().zip(&mut self.persons).enumerate() {
            let planned = person.plan.as_ref().is_some_and(|p| p.slot == slot);
            if !planned && *plans > 0 {
                let town = &sim.settlements.towns[i];
                let mood = *mood.get_or_insert_with(|| mood_of(sim, town));
                // Neighbours are those who can walk to each other.
                person.plan = self.parts[k].and_then(|part| {
                    *plans -= 1;
                    let same = |&(i, _): &(usize, &Resident)| self.parts[i] == Some(part);
                    let people: Vec<Resident> = self.people.iter().enumerate().filter(same).map(|p| *p.1).collect();
                    let me = people.iter().position(|p| p == who)?;
                    Place { town, ground, part, people: &people, mood }.plan(me, slot, person.plan.as_ref())
                });
            }
            let Some(plan) = &person.plan else {
                person.drawn = None;
                continue;
            };
            let m = plan.at(time);
            let last = person.drawn.map(|d| d.pos.y as f32);
            let Some(y) = ground.height_at(m.x, m.z).or(last) else { continue };
            let pos = Vec3::new(anchor.x + f64::from(m.x), f64::from(y), anchor.z + f64::from(m.z));
            if (pos - eye).length() > FOLK_RADIUS || out.len() >= MAX_SHOWN * FOLK_FLOATS {
                person.drawn = None;
                continue;
            }
            let d = person.ease(&m, pos, player, dt);
            if !sim.world.drawn_at((d.pos - Vec3::new(0.0, 0.1, 0.0)).floor()) {
                continue;
            }
            let look = looks::look(sim.settlements.towns[i].kind, who);
            let light = sim.world.light_at((d.pos + Vec3::new(0.0, 0.9, 0.0)).floor());
            let [a, b] = d.pose.pack();
            let size = if who.child { CHILD_SIZE } else { 0.95 + 0.1 * unit(who.seed ^ 0x51) as f32 };
            out.extend_from_slice(&[
                d.pos.x as f32,
                d.pos.y as f32,
                d.pos.z as f32,
                d.yaw as f32,
                a,
                b,
                d.phase as f32,
                d.head as f32,
                look.coat as f32,
                look.legs as f32,
                look.accent as f32,
                look.flags as f32,
                size,
                f32::from(light),
                unit(who.seed) as f32,
                f32::from(u8::from(who.child)),
            ]);
        }
    }
}

fn town_seed(t: &Town) -> u32 {
    hash2(0x70_77_6e, t.pos.x, t.pos.z)
}

/// What the town's people go by when they plan a slot.
fn mood_of(sim: &Sim, t: &Town) -> Mood {
    let recent = t.last_fed > 0 && sim.tick.saturating_sub(t.last_fed) <= DAY_TICKS;
    let fed = recent || sim.factory.depot_held(t.pos).is_some_and(|b| FOODS.iter().any(|f| b.count_like(f.item) > 0));
    let sky = Reading::at(&sim.atmosphere, sim.world.generator(), t.pos.x, t.pos.y, t.pos.z).sky.kind();
    Mood { seed: town_seed(t), fed, rain: sky >= Kind::Rain }
}

const _: () = assert!(DAY_TICKS.is_multiple_of(day::SLOT), "a day holds whole slots");

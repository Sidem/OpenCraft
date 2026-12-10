//! Coal generator: turns fuel (`recipes::fuel_energy`) into stored energy and gives its grid up to its
//! tier's power (`GENERATOR_TIERS`), only as much as the grid draws. Belts, miners and the panel bring fuel into its
//! one buffer; `Power::balance` lights the next item and draws the energy. Right-click opens its panel.
//!
//! Invariants: energy is counted in kW·ticks (1 kJ = `TICK_RATE`); `output` is last tick's supply
//! (for the view, not saved).

use crate::block::{tex, GENERATOR};
use crate::bytes::{ByteReader, ByteWriter};
use crate::inventory::Stack;
use crate::item::ItemId;
use crate::math::{anim_angle, IVec3, Vec3};
use crate::recipes::fuel_energy;
use crate::TICK_RATE;

use super::buffer::Buffer;
use super::panel::{Panel, ROLE_FUEL};
use super::render::push_box;
use super::{tier_mark, Factory, Kind, Machine};

/// Camera-relative chimney mouth offset from cell centre and emitter scale (`factory/smoke.rs`).
pub(super) const CHIMNEY_MOUTH: Vec3 = Vec3::new(-0.22, 0.82, -0.26);
pub(super) const SMOKE_SCALE: f32 = 0.45;

/// What a generator tier gives, Mk1 first.
pub struct GeneratorTier {
    /// kW at most.
    pub power: u32,
    /// How much energy a fuel item gives, in percent of its `fuel_energy`.
    pub yield_percent: u32,
}

/// The Mk1 generator's power, which saves from before version 16 counted in.
pub const GENERATOR_POWER: u32 = 60;

pub const GENERATOR_TIERS: [GeneratorTier; 2] =
    [GeneratorTier { power: GENERATOR_POWER, yield_percent: 100 }, GeneratorTier { power: 100, yield_percent: 125 }];

pub struct Generator {
    pub pos: IVec3,
    pub tier: u8,
    pub fuel: Buffer,
    /// Energy left from the fuel it lit, in kW·ticks.
    pub energy: u32,
    /// kW it supplied last tick (derived).
    pub output: u32,
    /// The fuel it lit this tick, until `Factory::update` reports it (derived, not saved).
    pub used: Vec<Stack>,
}

impl Generator {
    pub fn new(pos: IVec3) -> Generator {
        Generator {
            pos,
            tier: 0,
            fuel: Buffer::new(Kind::Generator.def().slots),
            energy: 0,
            output: 0,
            used: Vec::new(),
        }
    }

    pub fn stats(&self) -> &'static GeneratorTier {
        &GENERATOR_TIERS[self.tier as usize]
    }

    /// How many of `item` it would take now: fuel only, up to the buffer's room.
    pub fn room_for(&self, item: ItemId) -> u32 {
        if fuel_energy(item).is_some() {
            self.fuel.space_for(item)
        } else {
            0
        }
    }

    pub fn accept(&mut self, item: ItemId) -> bool {
        self.room_for(item) > 0 && self.fuel.add(item, 1) == 0
    }

    /// Whether it gave power last tick.
    pub fn running(&self) -> bool {
        self.output > 0
    }

    /// Whole kJ it holds.
    pub fn stored_kj(&self) -> u32 {
        self.energy / TICK_RATE
    }

    /// What it is doing (needs the factory for its grid).
    pub fn status_text(&self, f: &Factory) -> String {
        if f.is_off(self.pos) {
            return super::switch::SWITCHED_OFF.to_string();
        }
        let pole = f.generators.iter().position(|g| g.pos == self.pos).and_then(|i| f.power.gen_pole.get(i).copied());
        match pole.flatten() {
            _ if f.dirty => String::new(),
            None => f.power.grid_line(None),
            Some(_) if self.running() => format!("Supplying {} of {} kW", self.output, self.stats().power),
            Some(_) if self.fuel.total() == 0 && self.energy == 0 => "Out of fuel: bring coal ore or logs".to_string(),
            Some(_) => "Idle: nothing on its grid needs power".to_string(),
        }
    }

    /// The panel: its fuel, and how long what it holds lasts at this load (the status line needs the
    /// factory, so the caller adds it).
    pub fn panel(&self, status: String) -> Panel {
        Panel {
            block: GENERATOR,
            recipe: None,
            choosable: false,
            progress: 0,
            fire: if self.running() { (self.energy / self.output).div_ceil(TICK_RATE) } else { 0 },
            slots: vec![(ROLE_FUEL, self.fuel.slots[0])],
            status,
            filter: None,
        }
    }
}

impl Machine for Generator {
    fn pos(&self) -> IVec3 {
        self.pos
    }

    /// Core state: fuel and stored energy.
    fn write_state(&self, w: &mut ByteWriter) {
        w.ivec3(self.pos);
        self.fuel.write_state(w);
        w.u32(self.energy);
        w.u8(self.tier);
    }

    fn read_state(r: &mut ByteReader) -> Option<Generator> {
        let mut g = Generator::new(r.ivec3()?);
        g.fuel = Buffer::read_state(r, g.fuel.slots.len())?;
        // Before version 16 this was ticks of fire at full output.
        let n = r.u32()?;
        g.energy = if r.version >= 16 { n } else { n.saturating_mul(GENERATOR_POWER) };
        if r.version >= 21 {
            g.tier = r.u8()?;
        }
        ((g.tier as usize) < GENERATOR_TIERS.len()).then_some(g)
    }

    fn contents(&self) -> Vec<Stack> {
        self.fuel.contents()
    }

    fn describe(&self, f: &Factory) -> String {
        use super::describe::{hud_items, hud_stats, hud_status};
        let pole = f.generators.iter().position(|g| g.pos == self.pos).and_then(|i| f.power.gen_pole[i]);
        let (tone, text) = if f.is_off(self.pos) {
            ("off", super::switch::SWITCHED_OFF.to_string())
        } else if f.power.off.contains(&self.pos) {
            ("off", super::sensor::SWITCHED_OFF.to_string())
        } else if pole.is_none() {
            ("err", "Not wired to a pole".to_string())
        } else if self.fuel.total() == 0 && self.energy == 0 {
            ("err", "Out of fuel".to_string())
        } else {
            ("ok", self.status_text(f))
        };
        let mut lines = vec![hud_status(tone, &text)];
        if pole.is_some() && !f.dirty {
            lines.push(f.power.grid_bar(pole));
        }
        let s = self.fuel.slots[0];
        if !s.is_empty() {
            lines.extend(hud_items("Fuel", &[(s.item, s.count)]));
        }
        if self.energy > 0 {
            lines.extend(hud_stats(&[format!("{} kJ stored", self.stored_kj())]));
        }
        lines.push("\tRMB=Open".to_string());
        lines.join("\n")
    }

    /// A steam-engine look: an engine block with an upright flywheel on its flank that turns while it burns, a coal
    /// hopper, a tall chimney that smokes while it burns, and a status lamp.
    fn model(&self, out: &mut Vec<f32>, rel: Vec3, time: f64) {
        let body = [tex::GENERATOR_TOP, tex::GENERATOR_SIDE, tex::FRAME];
        push_box(out, rel + Vec3::new(0.0, -0.41, 0.0), 0.0, [0.94, 0.17, 0.94], 0.0, [tex::FRAME; 3], false);
        tier_mark::ring(out, rel + Vec3::new(0.0, -0.41, 0.0), 0.0, [0.47, 0.47], self.tier);
        push_box(out, rel + Vec3::new(-0.08, -0.12, 0.0), 0.0, [0.62, 0.42, 0.72], 0.0, body, false);
        // The flywheel stands in the y-z plane; its two spokes turn about x (the box pitch, slot 12).
        let spin = if self.running() { anim_angle(time * 5.0) } else { 0.0 };
        // Different thicknesses, so the crossing spokes never share a face (it would flicker).
        for spoke in [[0.06, 0.62, 0.12], [0.05, 0.12, 0.62]] {
            push_box(out, rel + Vec3::new(0.32, 0.0, 0.05), 0.0, spoke, 0.0, [tex::IRON_PLATE; 3], false);
            let n = out.len();
            out[n - 4] = spin;
        }
        push_box(out, rel + Vec3::new(0.34, 0.0, 0.05), 0.0, [0.08, 0.14, 0.14], 0.0, [tex::COPPER_INGOT; 3], false);
        let hopper = [tex::BOX_TOP, tex::GENERATOR_SIDE, tex::FRAME];
        push_box(out, rel + Vec3::new(-0.2, 0.2, 0.2), 0.0, [0.34, 0.24, 0.3], 0.0, hopper, false);
        push_box(out, rel + Vec3::new(-0.22, 0.38, -0.26), 0.0, [0.18, 0.76, 0.18], 0.0, [tex::SOOT; 3], false);
        push_box(out, rel + Vec3::new(-0.22, 0.78, -0.26), 0.0, [0.24, 0.06, 0.24], 0.0, [tex::SOOT; 3], false);
        let lamp = match (self.running(), self.fuel.total() > 0 || self.energy > 0) {
            (true, _) => tex::LAMP_GREEN,
            (false, true) => tex::FRAME,
            (false, false) => tex::LAMP_RED,
        };
        push_box(out, rel + Vec3::new(0.12, 0.12, 0.28), 0.0, [0.12, 0.08, 0.12], 0.0, [lamp; 3], false);
        if self.tier > 0 {
            let band = [tex::stripe(self.tier); 3];
            push_box(out, rel + Vec3::new(-0.08, -0.28, 0.0), 0.0, [0.66, 0.08, 0.76], 0.0, band, false);
        }
    }
}

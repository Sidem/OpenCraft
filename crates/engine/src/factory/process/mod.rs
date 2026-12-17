//! Processors: every machine that turns inputs into outputs is one `Processor` driven by its spec row
//! (`specs.rs`): which recipe categories it takes, burner or electric, how it picks a recipe, its buffers, its
//! numbers per tier, its model (`model.rs`) and what it says (`view.rs`). Saves before version 18 held smelters and
//! constructors in lists of their own (`legacy.rs`). Belts, miners and the panel deliver into it; it sorts fuel into its fuel buffer and takes only
//! what a recipe it may make uses (`Pick`; a recipe research still locks counts as unknown), at most a
//! stack (one slot) of each input item, so one input can't crowd out the others. Like a
//! box, it pushes one item a tick into the next belt leading away. A spec with a footprint
//! (`footprint/`) is several cells big, turned by `dir`, and takes and gives only at its ports.
//!
//! Invariants: a batch uses up its inputs when it starts and only starts when its outputs fit (and,
//! electric, while powered). Work is counted in thousandths of a Mk1 tick: a tier's `speed` times the
//! grid's power share, so batches finish exactly. A burner's fire holds work too, lights a new fuel
//! item only while a batch runs and burns `fuel` thousandths per unit of work. Changing the recipe hands
//! back the inputs, an unfinished batch's included.
//!
//! A recipe's byproducts (its outputs after the first) go to a separate buffer if the spec has one
//! (`side`), which belts take from at the footprint's `Role::Side` ports; once it holds `SIDE_ROOM` it
//! blocks the next batch and the status names the byproduct. Saved only for specs that have one.
//!
//! To add a processor: a spec row (`specs.rs`). New behaviour (flows) goes here.

mod ailab;
mod anchor;
mod assembly_view;
mod basic;
mod bench;
mod bulk;
mod center;
mod datacenter;
mod depot;
mod diesel;
mod display;
mod docks;
mod ejector;
mod extra;
mod fab;
mod facts;
mod farm_depot;
mod fishing;
mod food;
mod forester;
mod furnace_view;
mod gas;
mod grader;
mod ground;
mod grow_light;
mod hangar;
mod heater;
mod hoist;
mod hub;
mod hybrid;
mod hybrid_meshes;
mod hydro;
mod instruments;
mod intake;
mod kiln;
mod kinds;
mod laser;
mod launch;
mod legacy;
mod model;
mod nuclear;
mod optimizer;
mod parts;
mod pasture_gate;
mod pods;
mod port_mouth;
mod press_view;
mod pump;
mod rectenna;
mod recycler;
mod refinery;
mod rocket;
mod shape;
mod solar;
mod specs;
mod sprinkler;
mod state;
mod status;
mod steam;
mod steam_view;
mod stove;
mod thumper;
mod tower;
mod upgrader;
mod view;
mod washer;
mod weather_station;
mod work;

pub use bench::{
    puzzles::{INPUTS as BENCH_INPUTS, POSTS as BENCH_POSTS, PUZZLES, ROWS as PUZZLE_ROWS},
    POST_TOP, STEP_TICKS as BENCH_STEP_TICKS,
};
#[cfg(test)]
pub use bulk::GRAIN_SILO_CAP;
pub(super) use center::{needs_center, step_centers};
pub use depot::Want;
pub(super) use diesel::run as run_diesel;
pub(super) use display::draw_item;
pub(crate) use ejector::ICON as EJECTOR_ICON;
pub(super) use extra::Extra;
pub use facts::facts;
pub use fishing::{site_fault as platform_fault, PLATFORM_KW};
pub use forester::{survey as forester_survey, Patch as ForesterPatch, Survey as ForesterSurvey};
pub(super) use gas::run as run_gas;
pub use grader::{
    FloorStack, GraderInfo, DEFAULT_DEPTH as GRADER_DEFAULT_DEPTH, DEFAULT_WIDTH as GRADER_DEFAULT_WIDTH,
    FILL_CAP as GRADER_HOPPER_CAP, FLOOR_CHOICES as GRADER_FLOORS, MAX_DEPTH as GRADER_MAX_DEPTH,
    MAX_FLOOR_DEPTH as GRADER_MAX_FLOOR_DEPTH, MAX_FLOOR_LAYERS as GRADER_MAX_FLOOR_LAYERS,
    MAX_OFFSET as GRADER_MAX_OFFSET, MAX_WIDTH as GRADER_MAX_WIDTH, MIN_DEPTH as GRADER_MIN_DEPTH,
    MIN_WIDTH as GRADER_MIN_WIDTH,
};
pub(super) use hub::{bonus_at as hub_bonus_at, bonuses as hub_bonuses};
pub(super) use hydro::run as run_hydro;
pub(super) use kinds::Kinds;
pub use legacy::{read_constructor, read_smelter};
pub(super) use model::draw as draw_model;
pub(super) use nuclear::run as run_reactor;
pub(super) use optimizer::{bonus_at as optimizer_bonus_at, bonuses as optimizer_bonuses};
pub(super) use pods::run as run_pods;
pub use pods::{channel_colour, channel_name};
#[cfg(test)]
pub(super) use port_mouth::draw as draw_port_openings;
pub(super) use rectenna::{run as run_rectenna, sense_sources};
pub(super) use solar::run as run_renewables;
use solar::Store;
#[cfg(test)]
pub use specs::SPECS;
pub use specs::{first_maker, makes, spec, Energy, Pick, ProcessSpec, ProcessTier};
pub use status::Status;
use status::STATUSES;
use steam::Steam;
pub(super) use steam::{draw_water, link as link_steam, run_turbine};
pub use thumper::ThumperInfo;
pub use view::{tenths, tenths_a_minute};

use std::cell::Cell;

use crate::bytes::{ByteReader, ByteWriter};
use crate::inventory::Stack;
use crate::item::ItemId;
use crate::math::{IVec3, Vec3};
use crate::recipes::{burn_time, MachineRecipe};
use crate::research::Research;

use super::belt::Belt;
use super::buffer::Buffer;
use super::power::FULL_SPEED;
use super::{Factory, Machine};

/// Byproducts a machine holds before it stops for want of a belt to take them (a stack is more than
/// a player would notice filling).
const SIDE_ROOM: u32 = 16;

pub struct Processor {
    pub pos: IVec3,
    pub spec: &'static ProcessSpec,
    /// The way its placer faced (`footprint/`); its front faces back the other way.
    pub dir: u8,
    /// Index into `spec.tiers` (0 is Mk1).
    pub tier: u8,
    /// The chosen recipe (`Pick::Chosen`), a `MACHINE_RECIPES` index.
    pub recipe: Option<u16>,
    /// The batch in progress and the work it has had (thousandths of a Mk1 tick).
    pub batch: Option<u16>,
    /// The last batch started, which the product display shows (`display.rs`; derived, not saved: a loaded machine
    /// shows its batch in progress, else the product it holds, `guess_shown`).
    pub shown: Option<u16>,
    pub progress: u32,
    /// Work the fire can still fuel (burners, same units).
    pub burn: u32,
    pub input: Buffer,
    pub fuel: Buffer,
    pub out: Buffer,
    /// Byproducts (`spec.side` slots; none for most machines).
    pub side: Buffer,
    /// A boiler's or turbine's steam and water (steam.rs).
    pub steam: Steam,
    /// A panel's, accumulator's or water wheel's charge and flow (solar.rs, hydro.rs).
    pub store: Store,
    /// What only its kind keeps: a pumpjack's well, a center's unit, a drone port's fleet (extra.rs).
    pub extra: Extra,
    /// Last tick's power share, in thousandths (derived, for the readout).
    pub speed: u32,
    /// The machine-speed bonus research gives, in thousandths (derived; 1000 is none), set before each tick.
    pub boost: u32,
    /// Belt indices leading away from its output ports, and from its byproduct ports.
    pub outs: Vec<u32>,
    pub side_outs: Vec<u32>,
    pub next_out: usize,
    pub next_side: usize,
    /// Which port faces have a belt joined, a bit each in `port_faces` order (derived in `relink`, not saved; the port
    /// openings show it: `port_mouth.rs`).
    pub linked: u64,
    pub status: Status,
    /// What it made this tick, until `report_made` (derived, not saved).
    pub made: Vec<Stack>,
    /// What it used up this tick (batch inputs, fuel, barrels), until `report_made` (derived, not saved).
    pub used: Vec<Stack>,
    /// What the batch in progress took from the input buffer: its wood decides the wood of its output (derived, not
    /// saved: a batch loaded in progress makes the oak's item and gives back the recipe's own inputs).
    pub taken: Vec<Stack>,
    /// The time its product display was last drawn and its turn then (presentation only, `display.rs`).
    pub display_turn: Cell<(f64, f32)>,
}

impl Processor {
    pub fn new(pos: IVec3, spec: &'static ProcessSpec, tier: u8) -> Processor {
        let [input, fuel, out] = spec.buffers.map(Buffer::new);
        let status = if spec.pick == Pick::Chosen { Status::NoRecipe } else { Status::NoInput };
        let tier = tier.min(spec.tiers.len() as u8 - 1);
        Processor {
            pos,
            spec,
            dir: 0,
            tier,
            recipe: None,
            batch: None,
            shown: None,
            progress: 0,
            burn: 0,
            input,
            fuel,
            out,
            side: Buffer::new(spec.side),
            steam: Steam::default(),
            store: Store::default(),
            extra: Extra::new(spec),
            speed: 0,
            boost: FULL_SPEED,
            outs: Vec::new(),
            side_outs: Vec::new(),
            next_out: 0,
            next_side: 0,
            linked: 0,
            status,
            made: Vec::new(),
            used: Vec::new(),
            taken: Vec::new(),
            display_turn: Cell::new((0.0, 0.0)),
        }
    }

    /// This tier's numbers.
    pub fn stats(&self) -> &'static ProcessTier {
        &self.spec.tiers[self.tier as usize]
    }

    /// The colour of this tier's kit (`Family::colour`): the paint of its studs and band (the tier itself for most).
    pub fn tier_colour(&self) -> u8 {
        super::tiers::family(self.spec.block).map_or(self.tier, |f| f.colour(self.tier))
    }

    /// Switches to `recipe` (one it makes, or `None`) and returns the inputs it held, an unfinished
    /// batch's included.
    pub fn set_recipe(&mut self, recipe: Option<u16>) -> Vec<Stack> {
        let mut back = self.input.contents();
        back.extend(self.batch_inputs());
        self.input = Buffer::new(self.input.slots.len());
        (self.recipe, self.batch, self.progress) = (recipe, None, 0);
        self.taken.clear();
        self.status = if recipe.is_some() { Status::NoInput } else { Status::NoRecipe };
        back
    }

    /// One tick at `power` (thousandths: its grid's share, or full for burners): work on the batch
    /// (starting one if it can), then push an item out.
    pub fn step(&mut self, belts: &mut [Belt], power: u32, unlocked: &[bool]) {
        self.speed = power;
        match (self.energy(), self.spec.pick) {
            (Energy::Boiler, _) => self.boil(),
            (Energy::Beam, _) => {}
            (Energy::Hoist | Energy::Seismic | Energy::Cooling | Energy::Optimizer, _) => {
                self.status = if power > 0 { Status::Working } else { Status::NoPower }
            }
            (Energy::Compute, _) => self.run_datacenter(power),
            (e, _) if e.is_source() => {}
            (_, Pick::Recycle) => self.recycle(power),
            (_, Pick::Eject) => self.eject(),
            (_, Pick::Bulk) => self.bulk_step(belts),
            (_, pick)
                if pick.stores()
                    || matches!(
                        pick,
                        Pick::Hangar
                            | Pick::Pump
                            | Pick::Research
                            | Pick::Forest
                            | Pick::Grade
                            | Pick::Farm
                            | Pick::Irrigate
                            | Pick::GrowLight
                            | Pick::Heat
                            | Pick::Pasture
                            | Pick::Fish
                            | Pick::Bench
                    ) => {}
            _ => self.work(power, unlocked),
        }
        self.out.feed(&self.outs, &mut self.next_out, belts, self.pos);
        self.side.feed(&self.side_outs, &mut self.next_side, belts, self.pos);
    }

    /// Whether it would work this tick if powered (its grid counts it as demand).
    pub fn wants_power(&self, unlocked: &[bool], research: &Research) -> bool {
        match self.spec.pick {
            Pick::Research => return self.center_wants_power(research),
            Pick::Hangar => return self.port().is_some_and(|(_, h)| h.busy),
            Pick::Pump => return self.pump_wants_power(),
            Pick::Forest => return self.forest_wants_power(),
            Pick::Farm => return self.farm_wants_power(),
            Pick::GrowLight | Pick::Heat => return true,
            Pick::Pasture | Pick::Bench => return false,
            Pick::Fish => return self.net_wants_power(),
            Pick::Grade => return self.grader_wants_power(),
            Pick::Recycle => return self.recycle_wants_power(),
            Pick::Pods => return self.pod_wants_power(),
            _ => {}
        }
        matches!(self.energy(), Energy::Hoist | Energy::Seismic | Energy::Cooling | Energy::Optimizer)
            || self.datacenter_wants_power()
            || self.energy() == Energy::Electric
                && (self.batch.is_some() || self.next(unlocked).is_ok_and(|i| self.blocked(i).is_none()))
    }

    /// How its tier is driven.
    pub fn energy(&self) -> Energy {
        self.stats().energy
    }

    /// Whether it runs at its grid's power share (electric machines and winches).
    pub fn draws_power(&self) -> bool {
        matches!(
            self.energy(),
            Energy::Electric | Energy::Hoist | Energy::Seismic | Energy::Compute | Energy::Cooling | Energy::Optimizer
        )
    }

    /// kW it draws while it works (0 unless electric).
    pub fn power(&self) -> u32 {
        self.stats().power
    }

    fn is_fuel(&self, item: ItemId) -> bool {
        matches!(self.energy(), Energy::Burner | Energy::Boiler) && burn_time(item).is_some()
    }

    fn chosen(&self) -> Option<&'static MachineRecipe> {
        self.spec.recipe(self.recipe?)
    }

    fn batch_recipe(&self) -> Option<&'static MachineRecipe> {
        self.spec.recipe(self.batch?)
    }

    /// Contents excluding committed fuel slots (used for quest stock tracking so stove/furnace fuel never counts as
    /// gatherable crafting stock).
    pub(crate) fn non_fuel_contents(&self) -> Vec<Stack> {
        let mut all = self.input.contents();
        all.extend(self.out.contents());
        all.extend(self.side.contents());
        all.extend(self.batch_inputs());
        all.extend(self.study_contents());
        all.extend(self.owed_stacks());
        all.extend(self.grader_contents());
        all.extend(self.bulk_contents());
        all
    }

    fn batch_inputs(&self) -> Vec<Stack> {
        if !self.taken.is_empty() && self.batch.is_some() {
            return self.taken.clone();
        }
        let r = self.batch_recipe();
        r.map_or_else(Vec::new, |r| r.inputs.iter().map(|&(item, count)| Stack { item, count }).collect())
    }

    /// `None` if a saved recipe or batch isn't one it makes (damage).
    fn valid(self) -> Option<Processor> {
        let ok = |i: Option<u16>| i.is_none_or(|i| self.spec.recipe(i).is_some());
        (ok(self.recipe) && ok(self.batch)).then_some(self)
    }
}

impl Machine for Processor {
    fn pos(&self) -> IVec3 {
        self.pos
    }

    fn cells(&self) -> Vec<IVec3> {
        Processor::cells(self)
    }

    fn write_state(&self, w: &mut ByteWriter) {
        self.save(w);
    }

    fn read_state(r: &mut ByteReader) -> Option<Processor> {
        Processor::load(r)
    }

    /// Its buffers, plus the inputs of an unfinished batch (given back rather than lost).
    fn contents(&self) -> Vec<Stack> {
        let mut all = self.non_fuel_contents();
        all.extend(self.fuel.contents());
        all
    }

    fn describe(&self, f: &Factory) -> String {
        let mut text = self.readout();
        if self.is_center() {
            text.insert_str(text.rfind('\n').unwrap_or(text.len()), &self.center_line(&f.research));
        }
        text += &self.reservoir_line(f);
        text += &self.sky_line(f);
        text += &self.pods_line(f);
        let source = !matches!(self.energy(), Energy::Burner | Energy::Electric | Energy::Recipe | Energy::Boiler);
        match steam::grid_line(self, f).filter(|_| source && !f.dirty) {
            Some(grid) => format!("{text}\n{grid}"),
            None => text,
        }
    }

    fn model(&self, out: &mut Vec<f32>, rel: Vec3, time: f64) {
        model::draw(self, out, rel, time);
    }
}

impl Processor {
    /// Resets direction-dependent scan jobs when the processor is rotated in place (`factory/rotate/`).
    pub(super) fn on_rotated(&mut self) {
        match &mut self.extra {
            Extra::Forest(f) => *f = forester::Forest::default(),
            Extra::Grader(g) => g.reset_scan(),
            Extra::Farm(f) => *f = farm_depot::FarmState::default(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;

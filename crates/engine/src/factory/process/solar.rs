//! Solar power (Milestone 7): the solar panel (2×2×1) and the accumulator (2×2×2), processors that are power
//! sources and sinks on the grid of the pole they hang on, like a steam turbine (`steam.rs`).
//!
//! - A panel gives `SOLAR_KW` in full sun, scaled by `daytime::sunlight` of the core tick (nothing at night) and
//!   by the clouds over it (`sense`, `weather/`), and only what its grid lacks. Sun a grid doesn't use is spare and
//!   charges its accumulators.
//! - An accumulator holds `CHARGE_CAP` and gives up to `ACCUMULATOR_KW` when the sun falls short, before
//!   any generator or turbine burns fuel; it charges from spare sun only, at the same rate. Charge is in
//!   kW·ticks (1 kJ = `TICK_RATE`), saved for accumulators only. Nothing else here is saved.
//! - Power order each tick (`run`, called by `Power::balance` after the demands are added): panels, then
//!   accumulators discharge, then (in `power.rs`) generators and turbines, then spare sun charges.
//!
//! To add another source or store: an `Energy` variant, a spec here and its arm in `run`.

use crate::block::tex;
use crate::bytes::{ByteReader, ByteWriter};
use crate::daytime::sunlight;
use crate::weather::SunGrid;
use crate::TICK_RATE;

use super::super::footprint::{Footprint, Port};
use super::super::power::Power;
use super::super::power_mix::Source;
use super::instruments::Drive;
use super::model::{leaned, part, round, round_x, Look, Part};
use super::{Energy, Kinds, Pick, ProcessSpec, ProcessTier, Processor, Status};

/// What a panel gives in full sun, in kW.
pub const SOLAR_KW: u32 = 10;
/// What an accumulator holds: 10 MJ, in kW·ticks.
pub const CHARGE_CAP: u32 = 10_000 * TICK_RATE;
/// The most an accumulator gives or takes, in kW.
pub const ACCUMULATOR_KW: u32 = 60;
/// Panels in the same square of this many blocks share one reading of the clouds.
const CLOUD_CELL: i32 = 32;

/// A panel's or accumulator's state; other processors keep the default.
#[derive(Default)]
pub struct Store {
    /// An accumulator's charge, in kW·ticks.
    pub charge: u32,
    /// kW of sun a panel had last tick, and kW it or an accumulator gave and took (derived).
    pub sun: u32,
    pub given: u32,
    pub taken: u32,
    /// kW the water around a water wheel, or the satellites over a rectenna, give (derived; `hydro.rs`, `rectenna.rs`);
    /// a panel's share of the sun through the clouds, in thousandths (derived; `sense`).
    pub flow: u32,
    /// Falling-water side mask for a water wheel (derived; `hydro.rs`): bits 0..3 left (y=0..3), bits 4..7 right.
    pub hydro_mask: u8,
    /// A water wheel's rotation in turns (0..1) and angular speed in turns per tick (derived, presentation only).
    pub wheel_angle: f64,
    pub wheel_spin: f64,
}

const TIER: [ProcessTier; 1] = [ProcessTier { energy: Energy::Solar, speed: 1000, fuel: 0, power: 0 }];
const NO_PORTS: &[Port] = &[];

pub const SOLAR_SPEC: ProcessSpec = ProcessSpec {
    block: crate::block::SOLAR_PANEL,
    categories: &[],
    pick: Pick::ByInput,
    buffers: [0, 0, 0],
    side: 0,
    tiers: &TIER,
    footprint: Footprint { size: [2, 2, 1], ports: NO_PORTS },
    verb: "Generating",
    products: "power",
    waiting: "Idle",
    map_colour: 0x2f4fa8,
    compute: 0,
    parts: &SOLAR_PARTS,
};

pub const ACCUMULATOR_SPEC: ProcessSpec = ProcessSpec {
    block: crate::block::ACCUMULATOR,
    categories: &[],
    pick: Pick::ByInput,
    buffers: [0, 0, 0],
    side: 0,
    tiers: &[ProcessTier { energy: Energy::Accumulator, speed: 1000, fuel: 0, power: 0 }],
    footprint: Footprint { size: [2, 2, 2], ports: NO_PORTS },
    verb: "Storing",
    products: "power",
    waiting: "Idle",
    map_colour: 0x3fae6a,
    compute: 0,
    parts: &ACCUMULATOR_PARTS,
};

const CELLS: [u16; 3] = [tex::SOLAR_TOP, tex::SOLAR_SIDE, tex::FRAME];
const CASING: [u16; 3] = [tex::ACCUMULATOR_TOP, tex::ACCUMULATOR_SIDE, tex::FRAME];
const FRAME: Look = Look::Tex([tex::FRAME; 3]);
const STEEL: Look = Look::Tex([tex::STEEL; 3]);

/// A tilted dual-module ground-mount photovoltaic solar array: bolted steel foundation skids on a low banded plinth,
/// rear DC inverter junction box, A-frame support stanchions and transverse torque tube holding a sleek anodized
/// backing frame with two tilted monocrystalline glass solar modules, plus a corner status lamp.
const SOLAR_PARTS: [Part; 13] = [
    part([0.0, -0.46, 0.0], [1.92, 0.08, 1.92], Look::Band(tex::FRAME)),
    part([-0.68, -0.39, 0.0], [0.20, 0.06, 1.80], FRAME),
    part([0.68, -0.39, 0.0], [0.20, 0.06, 1.80], FRAME),
    part([0.0, -0.30, -0.56], [0.62, 0.24, 0.34], Look::Tex([tex::SOLAR_SIDE, tex::SOLAR_SIDE, tex::FRAME])),
    part([-0.68, -0.10, -0.56], [0.09, 0.52, 0.09], STEEL),
    part([0.68, -0.10, -0.56], [0.09, 0.52, 0.09], STEEL),
    part([-0.68, -0.26, 0.56], [0.09, 0.20, 0.09], STEEL),
    part([0.68, -0.26, 0.56], [0.09, 0.20, 0.09], STEEL),
    round_x([0.0, -0.06, 0.0], [1.62, 0.11, 0.11], STEEL),
    leaned(
        [0.0, 0.02, 0.0],
        [1.92, 0.06, 1.80],
        Look::Tex([tex::SOLAR_SIDE, tex::MAT_METAL, tex::SOLAR_SIDE]),
        0.0,
        0.28,
    ),
    leaned([-0.46, 0.068, 0.014], [0.88, 0.03, 1.72], Look::Tex(CELLS), 0.0, 0.28),
    leaned([0.46, 0.068, 0.014], [0.88, 0.03, 1.72], Look::Tex(CELLS), 0.0, 0.28),
    part([0.78, -0.32, 0.78], [0.12, 0.08, 0.12], Look::Lamp),
];

/// A casing with a five-step charge gauge, a roof plate, two
/// copper terminals and a status lamp.
const ACCUMULATOR_PARTS: [Part; 10] = [
    part([0.0, -0.9, 0.0], [1.96, 0.2, 1.96], Look::Band(tex::FRAME)),
    part([0.0, -0.05, 0.0], [1.8, 1.5, 1.8], Look::Tex(CASING)),
    part([0.0, 0.74, 0.0], [1.9, 0.1, 1.9], FRAME),
    round([-0.45, 0.93, 0.0], [0.24, 0.26, 0.24], Look::Tex([tex::COPPER_INGOT; 3])),
    round([0.45, 0.93, 0.0], [0.24, 0.26, 0.24], Look::Tex([tex::COPPER_INGOT; 3])),
    part([0.78, 0.86, 0.78], [0.14, 0.12, 0.14], Look::Lamp),
    round([-0.45, 0.815, 0.0], [0.44, 0.082, 0.44], Look::Tex([tex::MAT_EMBER; 3])),
    round([0.45, 0.815, 0.0], [0.44, 0.082, 0.44], Look::Tex([tex::MAT_AETHER; 3])),
    part([0.0, -0.03, 0.91], [0.66, 1.08, 0.06], FRAME),
    part([0.0, -0.39, 0.95], [0.0; 3], Look::Instrument(Drive::Charge)),
];

impl Processor {
    /// Charge percentage (`0..=100`) for an accumulator (`factory/sensor/logic.rs`).
    pub(in crate::factory) fn accumulator_pct(&self) -> u8 {
        ((u64::from(self.store.charge) * 100) / u64::from(CHARGE_CAP)).min(100) as u8
    }

    /// Writes the energy an accumulator, diesel generator, gas turbine or reactor holds (nothing for other processors).
    pub(super) fn write_store(&self, w: &mut ByteWriter) {
        if matches!(self.energy(), Energy::Accumulator | Energy::Diesel | Energy::Gas | Energy::Reactor) {
            w.u32(self.store.charge);
        }
    }

    pub(super) fn read_store(&mut self, r: &mut ByteReader) -> Option<()> {
        if matches!(self.energy(), Energy::Accumulator | Energy::Diesel | Energy::Gas | Energy::Reactor) {
            let cap = CHARGE_CAP
                .max(super::diesel::BARREL_KJ * TICK_RATE)
                .max(super::gas::MAX_GAS_CHARGE)
                .max(super::nuclear::CELL_CHARGE);
            self.store.charge = r.u32()?.min(cap);
        }
        Some(())
    }

    /// The status line of a panel or an accumulator (`None`: another processor).
    pub(super) fn solar_text(&self) -> Option<String> {
        let (s, kj) = (&self.store, |v: u32| v / TICK_RATE);
        match self.energy() {
            Energy::Solar if s.sun == 0 => Some("Night: no sunlight".to_string()),
            Energy::Solar => Some(format!("Sun {} of {SOLAR_KW} kW · giving {} kW", s.sun, s.given)),
            Energy::Accumulator => {
                let flow = match (s.given, s.taken) {
                    (0, 0) => "idle".to_string(),
                    (g, 0) => format!("giving {g} kW"),
                    (_, t) => format!("charging {t} kW"),
                };
                Some(format!("Charge {} of {} kJ · {flow}", kj(s.charge), kj(CHARGE_CAP)))
            }
            _ => None,
        }
    }
}

/// Each panel's share of the sun through the clouds this tick (thousandths, `weather::SunGrid`), kept in
/// `store.flow` for `run`. Read at the corner of the panel's `CLOUD_CELL`, so a field of panels costs a few lookups.
pub(in crate::factory) fn sense(processors: &mut [Processor], panels: &[u32], sun: &SunGrid) {
    let mut last: Option<((i32, i32), u32)> = None;
    for &i in panels {
        let p = &mut processors[i as usize];
        let cell = (p.pos.x.div_euclid(CLOUD_CELL) * CLOUD_CELL, p.pos.z.div_euclid(CLOUD_CELL) * CLOUD_CELL);
        let share = match last {
            Some((c, share)) if c == cell => share,
            _ => sun.share_at(cell.0, cell.1),
        };
        last = Some((cell, share));
        p.store.flow = share;
    }
}

/// One tick of every panel and accumulator on a grid: panels give what their grid lacks, accumulators fill
/// what is still lacking, and the spare sun charges accumulators. `Power::balance` adds the demands first.
pub(in crate::factory) fn run(power: &mut Power, processors: &mut [Processor], kinds: &Kinds, tick: u64) {
    let light = sunlight(tick) * SOLAR_KW;
    let grid_of = |power: &Power, i: usize| power.process_pole[i].map(|p| power.pole_grid[p as usize] as usize);
    let mut spare = vec![0u32; power.supply.len()];
    for &i in &kinds.solar {
        let (i, p) = (i as usize, &mut processors[i as usize]);
        let sun = light * p.store.flow / 1_000_000;
        p.store.sun = sun;
        p.store.given = 0;
        if let Some(grid) = grid_of(power, i) {
            let given = sun.min(power.demand[grid] - power.supply[grid].min(power.demand[grid]));
            power.give(Source::Solar, grid, given, sun);
            spare[grid] += sun - given;
            p.store.given = given;
        }
        p.status = if p.store.given > 0 { Status::Working } else { Status::NoInput };
    }
    for &i in &kinds.accumulator {
        let (i, p) = (i as usize, &mut processors[i as usize]);
        p.store.given = 0;
        p.store.taken = 0;
        if let Some(grid) = grid_of(power, i) {
            let unmet = power.demand[grid] - power.supply[grid].min(power.demand[grid]);
            let given = unmet.min(ACCUMULATOR_KW).min(p.store.charge);
            p.store.charge -= given;
            p.store.given = given;
            power.give(Source::Accumulator, grid, given, ACCUMULATOR_KW.min(p.store.charge));
            let taken = spare[grid].min(ACCUMULATOR_KW).min(CHARGE_CAP - p.store.charge);
            p.store.charge += taken;
            p.store.taken = taken;
            spare[grid] -= taken;
        }
        p.status = if p.store.given + p.store.taken > 0 { Status::Working } else { Status::NoInput };
    }
}

#[cfg(test)]
mod tests;

//! The build-menu card of a processing machine (`factory/facts.rs`): its size, how it is driven and the numbers of the
//! tier, all read from its `ProcessSpec`. A power source's output is a constant of its own module, named here.
//! To give a new processor its card: nothing, unless it has an `Energy` kind that is new; then add its arm.

use super::super::describe::fmt_int;
use super::super::facts::{fuel_names, Facts};
use super::hangar::TIERS as HANGAR_TIERS;
use super::specs::{Energy, Pick, ProcessSpec};
use super::steam::TURBINE_KW;
use crate::block::{BLAST_FURNACE, HOIST, THUMPER, WINCH};
use crate::item::{self, DIESEL_BARREL, FUEL_CELL, LPG_BARREL, METHANE_BARREL};

pub fn facts(spec: &ProcessSpec, tier: usize) -> Facts {
    let t = &spec.tiers[tier.min(spec.tiers.len() - 1)];
    let mut f = Facts::new(spec.footprint.size);
    match t.energy {
        Energy::Burner => f.fuel = Some(fuel_names()),
        Energy::Electric | Energy::Hoist | Energy::Seismic | Energy::Compute | Energy::Cooling | Energy::Optimizer => {
            f.uses = Some(t.power);
        }
        Energy::Recipe if spec.block == BLAST_FURNACE => f.stat("Heat", "From the coal it is given"),
        Energy::Recipe | Energy::Beam => {}
        Energy::Boiler => {
            f.fuel = Some(fuel_names());
            f.stat("Also needs", "Water, piped in");
        }
        Energy::Turbine => {
            f.makes = Some((TURBINE_KW, ""));
            f.stat("Needs", "Steam from boilers");
        }
        Energy::Solar => f.makes = Some((super::solar::SOLAR_KW, ", in full sun")),
        Energy::Accumulator => {
            f.makes = Some((super::solar::ACCUMULATOR_KW, ", from stored power"));
            f.stat("Stores", format!("{} kJ", fmt_int((super::solar::CHARGE_CAP / crate::TICK_RATE).into())));
        }
        Energy::Diesel => {
            f.fuel = Some(item::name(DIESEL_BARREL).to_string());
            f.makes = Some((super::diesel::DIESEL_KW, ""));
        }
        Energy::Gas => {
            f.fuel = Some(format!("{}, {}", item::name(METHANE_BARREL), item::name(LPG_BARREL)));
            f.makes = Some((super::gas::GAS_TURBINE_KW, ""));
        }
        Energy::Hydro => {
            f.makes = Some((super::hydro::MAX_KW, ", with flowing water"));
            f.stat("Needs", "Flowing water touching it");
        }
        Energy::Rectenna => {
            f.makes = Some((super::rectenna::MAX_KW, ", with five power satellites overhead"));
            f.stat("Needs", "Power satellites over it");
        }
        Energy::Reactor => {
            f.fuel = Some(item::name(FUEL_CELL).to_string());
            f.makes = Some((super::nuclear::REACTOR_KW, ""));
            f.stat("Also needs", "Water coolant, piped in");
        }
    }
    if matches!(spec.block, HOIST | WINCH) {
        f.stat("Lifts", "You, fast, up the shaft beside it");
    }
    if spec.block == THUMPER {
        f.stat("Cross-section", "64 blocks wide down to bedrock");
        let clarity = match tier {
            0 => "Standard (dense bands, caves, water)",
            1 => "High (mineral classes & player tunnels)",
            _ => "Tomographic (exact ore signatures)",
        };
        f.stat("Clarity", clarity);
    }
    if matches!(spec.pick, Pick::Chosen | Pick::ByInput | Pick::Research) && t.speed != 1000 {
        let (whole, tenth) = (t.speed / 1000, t.speed % 1000 / 100);
        f.stat("Speed", if tenth == 0 { format!("×{whole}") } else { format!("×{whole}.{tenth}") });
    }
    if spec.compute != 0 {
        let n = fmt_int(spec.compute.unsigned_abs().into());
        f.stat(if spec.compute > 0 { "Makes compute" } else { "Uses compute" }, format!("{n} TF"));
    }
    if spec.pick == Pick::Hangar {
        let h = &HANGAR_TIERS[tier.min(HANGAR_TIERS.len() - 1)];
        f.stat("Fleet", format!("{} drones", h.fleet));
        f.stat("Reach", format!("{} blocks", h.reach));
        f.stat("Cargo range", format!("{} blocks", h.cargo_range));
    }
    if spec.pick == Pick::Bulk {
        f.stat("Holds", "1,000 t (100,000 items, one crop/feed/staple)");
    } else if spec.pick == Pick::Farm {
        f.stat("Field", "16×16 cells (5.76 ha) behind bay");
        f.stat("Recovery", "100% crop + straw");
    } else if spec.pick == Pick::Irrigate {
        f.stat("Also needs", "Water, piped in");
        f.stat("Coverage", "6-block radius (13×13)");
    } else if spec.pick == Pick::GrowLight {
        f.stat("Coverage", "6-block radius, up to 8 blocks below");
    } else if spec.pick == Pick::Heat {
        f.stat("Coverage", "6-block radius (+18°C enclosed)");
    } else if spec.pick == Pick::Fish {
        f.stat("Stands", "On the sea, over a fishing ground");
        f.stat("Fishes", "1/4 of what a ground can give");
    } else if spec.pick == Pick::Pasture {
        f.stat("Pasture", "Up to 32×32 fenced grass, 32 autonomous head");
    } else if spec.pick == Pick::Bench {
        f.stat("Puzzles", super::bench::puzzles::PUZZLES.len().to_string());
        f.stat("Posts", "3 signals in, 2 out");
    } else if spec.pick.stores() {
        f.stat("Holds", format!("{} stacks", spec.buffers[2]));
    }
    f
}

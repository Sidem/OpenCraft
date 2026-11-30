//! The cooling tower (Milestone 11, the Cooling tech): a 3×3×5 fan tower that closes a datacenter's water loop.
//!
//! - It draws `TOWER_KW` whenever it hangs on a pole, and has a water inlet (`Role::Water`) like a datacenter: a pipe
//!   from a pump keeps its small tank (`steam.water`, `draw_water`) at a few units, the tower's makeup water.
//! - A datacenter on one of its water networks (`seat`, derived at every relink: at most `TOWER_SERVES` to a tower,
//!   lower processor indices first) takes its coolant from the tower instead of the pump while the tower is powered
//!   and has water: the hot water goes to the tower and comes back cool (`circulate`), and the tower loses only one
//!   unit in `LOOP_LOSS` that way, so the pump's pool is drained at a twentieth of the open-loop rate.
//! - Without power or water the datacenter simply falls back to the pump, as before.
//! - Saved like any water-using processor: the tank is `steam.water`, the circulation count is `progress`. The seats
//!   (`steam.tower`, and the tower's `steam.boilers`: its datacenters) and `steam.looped` are derived, never saved.
//!
//! To add a second kind of tower: a spec row with `Energy::Cooling`; the pairing takes any.

use crate::block::{tex, COOLING_TOWER};

use super::super::footprint::{Footprint, Port, Role, Side, Which};
use super::super::power::NOT_WIRED;
use super::model::{part, round, tapered, Look, Part};
use super::{Energy, Pick, ProcessSpec, ProcessTier, Processor, Status};

/// What a tower's fans draw on its grid, in kW.
pub const TOWER_KW: u32 = 300;
/// Datacenters one tower cools.
pub const TOWER_SERVES: usize = 2;
/// Of this many units a datacenter takes through the loop, one is lost (to evaporation) from the tower's tank.
pub const LOOP_LOSS: u32 = 20;

pub const TOWER_SPEC: ProcessSpec = ProcessSpec {
    block: COOLING_TOWER,
    categories: &[],
    pick: Pick::ByInput,
    buffers: [0, 0, 0],
    side: 0,
    tiers: &[ProcessTier { energy: Energy::Cooling, speed: 1000, fuel: 0, power: TOWER_KW }],
    footprint: Footprint {
        size: [3, 3, 5],
        ports: &[Port { side: Side::Left, role: Role::Water, cell: Which::Nth(1) }],
    },
    verb: "Cooling",
    products: "water",
    waiting: "Idle",
    map_colour: 0x8aa0b4,
    compute: 0,
    parts: &PARTS,
};

impl Processor {
    /// The status line of a cooling tower (`None`: another processor).
    pub(super) fn tower_text(&self) -> Option<String> {
        if self.energy() != Energy::Cooling {
            return None;
        }
        let n = self.steam.boilers.len();
        Some(match self.status {
            Status::Working if self.steam.water == 0 => {
                "Out of makeup water: pipe its blue inlet to a pump with water in reach".to_string()
            }
            Status::Working if n == 0 => {
                "No datacenter: pipe its blue inlet to the same pipes as a datacenter's inlet".to_string()
            }
            Status::Working => {
                format!("Cooling {n} of {TOWER_SERVES} datacenters · {} units of makeup water", self.steam.water)
            }
            _ => NOT_WIRED.to_string(),
        })
    }

    /// Whether a datacenter can draw its coolant through this tower now: powered and holding makeup water.
    pub(super) fn tower_ready(&self) -> bool {
        self.energy() == Energy::Cooling && self.status == Status::Working && self.steam.water > 0
    }
}

/// Gives datacenter `d` a unit of coolant (`unit` of its tank's measure) through tower `t`, which loses one unit of
/// its own water in every `LOOP_LOSS` circulated.
pub(super) fn circulate(processors: &mut [Processor], d: usize, t: usize, unit: u32) {
    processors[d].steam.water += unit;
    let tower = &mut processors[t];
    tower.progress += 1;
    if tower.progress >= LOOP_LOSS {
        tower.progress = 0;
        tower.steam.water -= 1;
    }
}

/// Pairs every datacenter with a tower on one of its water networks (`link`, after the networks are known).
pub(super) fn seat(processors: &mut [Processor]) {
    let towers: Vec<usize> = (0..processors.len()).filter(|&i| processors[i].energy() == Energy::Cooling).collect();
    for d in 0..processors.len() {
        if processors[d].energy() != Energy::Compute {
            continue;
        }
        let shares = |t: usize| processors[t].steam.nets.iter().any(|n| processors[d].steam.nets.contains(n));
        let found = towers.iter().copied().find(|&t| processors[t].steam.boilers.len() < TOWER_SERVES && shares(t));
        processors[d].steam.tower = found.map(|t| t as u32);
        if let Some(t) = found {
            processors[t].steam.boilers.push(d as u32);
        }
    }
}

const SHELL: [u16; 3] = [tex::TOWER_TOP, tex::TOWER_SIDE, tex::CONCRETE];
const PIER: Look = Look::Tex([tex::CONCRETE, tex::CONCRETE, tex::FRAME]);

/// Across and deep 3, 5 high (±1.5, ±1.5, ±2.5): an iconic hyperbolic natural-draft concrete cooling tower — banded
/// plinth, circular cold-water collection basin with open shimmering water pool, an open colonnade of eight concrete
/// support piers around the recessed cooling fill core, a smooth three-stage hyperbolic concrete shell narrowing to
/// its waist and flaring back out to the crown stiffening ring, a top vapor plume (`Look::Smoke`), a left water riser
/// pipe, and a status lamp.
const PARTS: [Part; 20] = [
    part([0.0, -2.40, 0.0], [2.96, 0.20, 2.96], Look::Band(tex::FRAME)),
    round([0.0, -2.10, 0.0], [2.84, 0.42, 2.84], Look::Tex([tex::TOWER_TOP, tex::CONCRETE, tex::FRAME])),
    round([0.0, -1.88, 0.0], [2.60, 0.04, 2.60], Look::Tex([tex::WATER; 3])),
    // Recessed central wet-fill packing core visible through the open air-intake colonnade.
    round([0.0, -1.56, 0.0], [2.04, 0.62, 2.04], Look::Tex([tex::TOWER_TOP, tex::TOWER_SIDE, tex::FRAME])),
    // Eight perimeter concrete support piers framing the open air-intake ring (rooted into the basin wall).
    round([1.22, -1.60, 0.0], [0.18, 0.68, 0.18], PIER),
    round([-1.22, -1.60, 0.0], [0.18, 0.68, 0.18], PIER),
    round([0.0, -1.60, 1.22], [0.18, 0.68, 0.18], PIER),
    round([0.0, -1.60, -1.22], [0.18, 0.68, 0.18], PIER),
    round([0.86, -1.60, 0.86], [0.18, 0.68, 0.18], PIER),
    round([-0.86, -1.60, 0.86], [0.18, 0.68, 0.18], PIER),
    round([0.86, -1.60, -0.86], [0.18, 0.68, 0.18], PIER),
    round([-0.86, -1.60, -0.86], [0.18, 0.68, 0.18], PIER),
    // Smooth three-stage hyperbolic concrete shell: converges to a narrow throat, then flares out to the crown.
    tapered([0.0, -0.72, 0.0], [2.82, 1.12, 2.82], Look::Tex(SHELL), 0.80),
    tapered([0.0, 0.36, 0.0], [2.26, 1.12, 2.26], Look::Tex(SHELL), 0.82),
    tapered([0.0, 1.56, 0.0], [1.85, 1.36, 1.85], Look::Tex(SHELL), 1.18),
    // Reinforced concrete crown stiffening ring, recessed fan throat, and rising condensation vapor plume.
    round([0.0, 2.29, 0.0], [2.26, 0.14, 2.26], Look::Tex([tex::TOWER_TOP, tex::CONCRETE, tex::CONCRETE])),
    round([0.0, 2.34, 0.0], [1.94, 0.06, 1.94], Look::Tex([tex::TOWER_TOP; 3])),
    part([0.0, 2.42, 0.0], [1.55, 0.0, 0.0], Look::Smoke),
    // External makeup-water circulation riser pipe on the left inlet side.
    round([-1.34, -1.62, 0.0], [0.24, 1.06, 0.24], Look::Tex([tex::STEEL, tex::PIPE_WATER, tex::STEEL])),
    part([1.26, -2.14, 1.32], [0.16, 0.12, 0.14], Look::Lamp),
];

#[cfg(test)]
mod tests;

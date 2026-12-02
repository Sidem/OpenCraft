//! Hand recipes of the power grid's wiring (`factory/pole.rs`), listed in `RECIPES`. To add one: a `pub const`
//! here, and its name in `RECIPES`.

use crate::block::*;
use crate::item::*;

use super::{b, Group, Recipe};

pub const LONG_POLE_RECIPE: Recipe = Recipe {
    output: b(LONG_POLE),
    group: Group::Power,
    count: 1,
    // Three kinds, none over a stack, so an assembler makes it too (`automate.rs`).
    inputs: &[(STEEL_BEAM, 12), (ALUMINIUM_PLATE, 16), (COPPER_WIRE, 60)],
    blurb: "A lattice tower, 2×2 and 3 high, for power lines that cross the wilderness to far mines and oil wells. \
            It links to other long-distance poles up to 160 blocks away, but to an ordinary pole only within 16. \
            Wire it by hand like a pole (right-click to select it, crouch-click to link); it powers machines within 10 \
            blocks and takes 6 connections. A new one wires itself to the nearest powered pole it can reach.",
};

pub const CABLE_RECIPE: Recipe = Recipe {
    output: b(CABLE),
    group: Group::Power,
    count: 4,
    inputs: &[(IRON_PLATE, 1), (COPPER_WIRE, 2)],
    blurb: "A cable to hang down a shaft or along a tunnel where poles don't belong. Click near a pole and the \
            cable drops to the ground (crouch places just one); a machine within 2 blocks of a cable is powered.",
};

pub const POWER_BELT_RECIPE: Recipe = Recipe {
    output: POWER_BELT_ITEM,
    group: Group::Logistics,
    count: 2,
    inputs: &[(b(BELT), 2), (COPPER_WIRE, 4), (IRON_PLATE, 2)],
    blurb: "A conveyor belt with a single-pole power terminal. Wire power poles to Power Belts on different sides \
            of a connected belt network to bridge their grids losslessly along belts, lifts, underpasses and routers.",
};

pub const POWER_BELT_MK2_RECIPE: Recipe = Recipe {
    output: POWER_BELT_MK2,
    group: Group::Logistics,
    count: 1,
    inputs: &[(POWER_BELT_ITEM, 1), (GREEN_KIT, 1)],
    blurb: "Power Belt at Belt Mk2 speed (2 blocks/s). Or upgrade a placed Power Belt with a green kit.",
};

pub const POWER_BELT_MK3_RECIPE: Recipe = Recipe {
    output: POWER_BELT_MK3,
    group: Group::Logistics,
    count: 1,
    inputs: &[(POWER_BELT_MK2, 1), (BLUE_KIT, 1)],
    blurb: "Power Belt at Belt Mk3 speed (4 blocks/s). Or upgrade a placed Power Belt with a blue kit.",
};

pub const POWER_BELT_MK4_RECIPE: Recipe = Recipe {
    output: POWER_BELT_MK4,
    group: Group::Logistics,
    count: 1,
    inputs: &[(POWER_BELT_MK3, 1), (VIOLET_KIT, 1)],
    blurb: "Power Belt at Belt Mk4 speed (8 blocks/s). Or upgrade a placed Power Belt with a purple kit.",
};

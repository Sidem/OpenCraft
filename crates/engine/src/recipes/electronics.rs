//! Hand recipes of Electronics (Milestone 7: `factory/process/`), listed in `RECIPES`. Silicon and circuits are
//! machine recipes (`machine.rs`). To add one: a `pub const` here, and its name in `RECIPES`.

use crate::block::*;
use crate::item::*;

use super::{b, Group, Recipe};

pub const ARC_FURNACE_RECIPE: Recipe = Recipe {
    output: b(ARC_FURNACE),
    group: Group::Production,
    count: 1,
    inputs: &[(STEEL_PLATE, 10), (b(STONE_BRICKS), 16), (COPPER_WIRE, 24)],
    blurb: "Makes silicon from a quartz ore and a coal, 4 seconds a piece. It is 2×2×2 (R turns it before you \
            place it): belts bring both in at the hatches on its back and sides, silicon leaves by the front. \
            Choose its recipe in its panel. Needs 120 kW.",
};

pub const SENSOR_RECIPE: Recipe = Recipe {
    output: b(SENSOR),
    group: Group::Logistics,
    count: 1,
    inputs: &[(CIRCUIT, 1), (IRON_PLATE, 1)],
    blurb:
        "Reads what is behind it (a box, a belt, a tank, the soil, the sun, a town) and says on or off. It can also be \
            a switch, a timer, or a gate that listens to others: AND, OR, NOT, XOR, a toggle, a delay. Its front \
            switches the machine it faces (R turns it); with Copper Wire in hand you lead its signal anywhere else. \
            Burners and belts ignore it.",
};

pub const LOGIC_BENCH_RECIPE: Recipe = Recipe {
    output: LOGIC_BENCH_ITEM,
    group: Group::Logistics,
    count: 1,
    inputs: &[(b(PLANKS), 8), (IRON_PLATE, 4), (COPPER_WIRE, 4), (CIRCUIT, 2)],
    blurb: "Sixteen small puzzles about sensors and signals, each one a job your factory has. Wire a circuit between \
            its posts and let it try. It is 5 blocks wide and needs no power.",
};

pub const DRONE_PORT_RECIPE: Recipe = Recipe {
    output: b(DRONE_PORT),
    group: Group::Logistics,
    count: 1,
    inputs: &[(STEEL_PLATE, 24), (CIRCUIT, 12), (PROCESSOR, 2), (MOTOR, 4)],
    blurb: "A 3×3 landing pad for construction drones (R turns it before you place it). Put drones in by hand \
            or by belt; they build your ghosts and tear down what you mark in ghost mode (B), taking what they \
            need from storage boxes touching the pad and putting what they gather into them. Needs power \
            while drones are out: 40 kW.",
};

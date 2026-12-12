//! Techs added after the frontier map (76 on), at the open end of [`super::TECHS`]: saves store progress by index, so
//! a new tech goes here whatever its ring, and its `ring` and `wedge` place it on the research screen.
//! To add one: a row here, its index in `ids.rs`, and `TECHS` grows by itself.

use crate::item::{
    ABATTOIR_ITEM, BLUE_PACK, DAIRY_ITEM, ELEVATOR_ANCHOR_ITEM, FARM_DEPOT_ITEM, FISHING_PLATFORM_ITEM,
    FISH_HOUSE_ITEM, GOLD_PACK, GRAIN_SILO_ITEM, GREEN_PACK, GROW_LIGHT_ITEM, HEATER_ITEM, MILL_ITEM,
    PASTURE_GATE_ITEM, RED_PACK, SITE_GRADER_ITEM, SPRINKLER_ITEM, VIOLET_PACK, WEATHER_STATION_ITEM,
};
use crate::recipes::{AMBER_ROW, CLAY_BRICK_ROW, PORCELAIN_ROW, TERRACOTTA_ROW, TURQUOISE_ROW};

use super::ids::*;
use super::rings::{Ring, Wedge};
use super::{Feature, Tech, Unlock};

pub(super) const LATER: [Tech; 9] = [
    Tech {
        name: "Clay & Kilns",
        blurb: "Clay from river banks and lake beds: any furnace fires it into clay bricks, and the Glass Kiln into \
                terracotta roof tiles.",
        ring: Ring::Green,
        wedge: Wedge::Building,
        deed: None,
        needs: &[GLASS],
        packs: &[RED_PACK, GREEN_PACK],
        units: 30,
        seconds: 10.0,
        unlocks: &[Unlock::MachineRecipe(CLAY_BRICK_ROW), Unlock::MachineRecipe(TERRACOTTA_ROW)],
    },
    Tech {
        name: "Porcelain & Glazes",
        blurb: "White kaolin from weathered highland granite, fired in the Glass Kiln with granite into porcelain \
                tiles; porcelain with copper green or iron red pigment fires into turquoise or amber glazed tiles.",
        ring: Ring::Blue,
        wedge: Wedge::Building,
        deed: None,
        needs: &[GLASS],
        packs: &[RED_PACK, GREEN_PACK, BLUE_PACK],
        units: 40,
        seconds: 15.0,
        unlocks: &[
            Unlock::MachineRecipe(PORCELAIN_ROW),
            Unlock::MachineRecipe(TURQUOISE_ROW),
            Unlock::MachineRecipe(AMBER_ROW),
        ],
    },
    Tech {
        name: "Space Elevator",
        blurb: "The elevator anchor (5×5) stands by a town or a city and raises a tether into the sky, 64 blocks a \
                section for eight sections, each a large order of steel beams, aluminium, plastic, chips and rocket fuel.",
        ring: Ring::Sky,
        wedge: Wedge::TownsLife,
        deed: None,
        needs: &[ROCKETRY],
        packs: &[RED_PACK, GREEN_PACK, BLUE_PACK, VIOLET_PACK, GOLD_PACK],
        units: 400,
        seconds: 60.0,
        unlocks: &[Unlock::Recipe(ELEVATOR_ANCHOR_ITEM)],
    },
    Tech {
        name: "Meteorology",
        blurb: "The Weather Station measures the air around it: temperature, humidity, pressure, wind, clouds and rain, \
                drawn on the map. Lows bring rain from the west; highs clear the sky.",
        ring: Ring::Blue,
        wedge: Wedge::Survey,
        deed: None,
        needs: &[ELECTRONICS],
        packs: &[RED_PACK, GREEN_PACK, BLUE_PACK],
        units: 40,
        seconds: 15.0,
        unlocks: &[Unlock::Recipe(WEATHER_STATION_ITEM)],
    },
    Tech {
        name: "Site Grading",
        blurb: "The Site Grader, a steel bucket-wheel machine, levels a whole building pad flush with the ground it \
                stands on: it cuts hills, fills hollows from what it cut and can pave the finished floor.",
        ring: Ring::Blue,
        wedge: Wedge::Building,
        deed: None,
        needs: &[STEELMAKING, ASSEMBLY],
        packs: &[RED_PACK, GREEN_PACK, BLUE_PACK],
        units: 60,
        seconds: 20.0,
        unlocks: &[Unlock::Recipe(SITE_GRADER_ITEM)],
    },
    // One tech per food source, each its gatherer and its processor (`food::SORTING`): fish, crops, animals.
    // A find (`rings::FINDS`): hidden until the first fish is caught on a rod (`FISH-HAND`).
    Tech {
        name: "Fishing Grounds",
        blurb: "Fish live in patches of shallow sea, where the sea birds circle. The map shows every ground you have \
                sailed past, what lives there and how much is left. A Fishing Platform nets them, and the Fish House \
                splits any fish into fillet, fish oil and fishmeal.",
        ring: Ring::Blue,
        wedge: Wedge::Sea,
        deed: None,
        needs: &[],
        packs: &[RED_PACK, GREEN_PACK, BLUE_PACK],
        units: 30,
        seconds: 15.0,
        unlocks: &[
            Unlock::Feature(Feature::FishingGrounds),
            Unlock::Recipe(FISHING_PLATFORM_ITEM),
            Unlock::Recipe(FISH_HOUSE_ITEM),
        ],
    },
    Tech {
        name: "Fields & Crops",
        blurb: "The Farm Depot's tractor tills, sows and harvests the 16×16 field behind it. The Mill sorts different crops \
                into flour, vegetable oil and vegetable protein; sprinklers water dry fields, and a grain silo keeps \
                the harvest for the winter.",
        ring: Ring::Blue,
        wedge: Wedge::TownsLife,
        deed: None,
        needs: &[SETTLEMENTS, ASSEMBLY, FLUID_HANDLING],
        packs: &[RED_PACK, GREEN_PACK, BLUE_PACK],
        units: 50,
        seconds: 20.0,
        unlocks: &[
            Unlock::Recipe(FARM_DEPOT_ITEM),
            Unlock::Recipe(MILL_ITEM),
            Unlock::Recipe(SPRINKLER_ITEM),
            Unlock::Recipe(GRAIN_SILO_ITEM),
        ],
    },
    Tech {
        name: "Pastures",
        blurb: "A Pasture Gate in a fence of grass keeps a herd: cattle for milk, sheep for wool, chickens for eggs, \
                pigs for meat. A harbour trades the first animals. The Dairy splits milk, and the Abattoir any \
                animal, into food for the towns.",
        ring: Ring::Blue,
        wedge: Wedge::TownsLife,
        deed: None,
        needs: &[SETTLEMENTS, MECHANICS],
        packs: &[RED_PACK, GREEN_PACK, BLUE_PACK],
        units: 50,
        seconds: 20.0,
        unlocks: &[Unlock::Recipe(PASTURE_GATE_ITEM), Unlock::Recipe(DAIRY_ITEM), Unlock::Recipe(ABATTOIR_ITEM)],
    },
    Tech {
        name: "Greenhouses",
        blurb: "Cold and frost threaten outdoor harvests. Glass a field in, warm it with greenhouse heaters and light it with \
                grow lights, and crops grow all year.",
        ring: Ring::Violet,
        wedge: Wedge::TownsLife,
        deed: None,
        needs: &[FIELDS_AND_CROPS],
        packs: &[RED_PACK, GREEN_PACK, BLUE_PACK, VIOLET_PACK],
        units: 100,
        seconds: 30.0,
        unlocks: &[Unlock::Recipe(HEATER_ITEM), Unlock::Recipe(GROW_LIGHT_ITEM)],
    },
];

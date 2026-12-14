//! The side tips: a feature that can come at many points of the main order (towns, slag, food) is taught when its tech
//! is researched, ahead of the main tips, until it is done once. They never move `hints::progress`.
//!
//! The host numbers them from `SIDE_BASE`, so main tips appended later don't renumber the ones a player skipped. The
//! open ones take turns on the card (`web/src/ui/tip-turns.ts`), so a tip a player can't act on yet hides no other.
//! To add one: append a row to `SIDE_HINTS` (its place is its bit in `Sim::taught`, `lessons.rs`).

use crate::block::{CRUSHER, FARM_DEPOT, PASTURE_GATE, POD_LAUNCHER, SLAG};
use crate::factory::{Factory, Kind};
use crate::item::{OILY_FISH, WHITE_FISH};
use crate::lessons::SIDE_BIT;
use crate::settlements::{Settlements, HARBOUR};

use super::tech_done;

/// A side tip: shown once the tech named `after` is researched and `ready`, until `done`.
pub struct SideHint {
    pub after: &'static str,
    pub text: &'static str,
    pub(super) ready: fn(&Factory, &Settlements) -> bool,
    pub(super) done: fn(&Factory, &Settlements) -> bool,
}

fn always(_: &Factory, _: &Settlements) -> bool {
    true
}

fn harbour_ready(_: &Factory, s: &Settlements) -> bool {
    s.towns.iter().any(|t| !t.dormant && t.kind == HARBOUR && t.built >= 1)
}

/// The host's number for `SIDE_HINTS[0]`.
pub const SIDE_BASE: usize = 1000;

pub const SIDE_HINTS: &[SideHint] = &[
    SideHint {
        after: "Settlements",
        text: "Found a town: hold a *town depot* and its outline turns green where a town fits, while the map ([M]) \
               shades the places each kind fits. A *harbour* stands on a sea shore, a *river town* on a river or lake \
               bank, a *highland workshop* in the granite highlands and a *basalt forge* in the basalt fields, 300 \
               blocks apart and away from spawn. Each kind gives a perk once its camp stands.",
        ready: always,
        done: |_, s| !s.towns.is_empty(),
    },
    SideHint {
        after: "Settlements",
        text: "Feed your town: belt goods into the depot's back and sides, or [Right-click] it to put them in. Its \
               panel shows the order that builds the next stage and, once the camp stands, the *upkeep* it uses every \
               minute. Without a minute's upkeep it *stalls*: it stops growing and its perk pauses until supplied.",
        ready: always,
        done: |_, s| s.towns.iter().any(|t| t.built >= 1),
    },
    SideHint {
        after: "Settlements",
        text: "Supply it from far: towns stand far from your base, so carry their goods with *cargo drones* between \
               two drone ports, a *train* line or *drop pods*. The maps mark each town, ringed red while it stalls.",
        ready: always,
        done: |f, s| {
            let far = f.count(Kind::Rail) > 0
                || f.processors_of(POD_LAUNCHER) > 0
                || f.ports().iter().any(|p| p.couriers > 0);
            s.towns.iter().any(|t| t.built >= 2) || (!s.towns.is_empty() && far)
        },
    },
    SideHint {
        after: "Ore Crushing",
        text: "Slag into sand: a *crusher* grinds the slag of your blast furnaces into *sand*, so steel feeds your \
               glass and concrete. Belt a furnace's slag hatch into a crusher.",
        ready: always,
        done: |f, _| f.any_fed(CRUSHER, SLAG.into()),
    },
    SideHint {
        after: "Settlements",
        text:
            "Food: deliver it to a depot for an optional local discount. For seeds, pick the wild field of *potatoes* by the first ruin. With a potato selected, [Right-click] grass to till, then again to sow.",
        ready: always,
        done: |_, _| false,
    },
    SideHint {
        after: "Fields & Crops",
        text: "Farm by machine: set a *Farm Depot* with its back to flat grass and wire it to a pole. Put wheat, \
               potatoes or soybeans in as *seed* (a *harbour* trades some): its tractor tills, sows and harvests the \
               16×16 field behind it, and the crop comes out of the front, ready for a *Mill*. The depot keeps seed. \
               Store the surplus for cold weather.",
        ready: always,
        done: |f, _| f.any_running(FARM_DEPOT),
    },
    SideHint {
        after: "Pastures",
        text: "Keep animals: close off some grass with *Wood Fence*, with a *Pasture Gate* in the line. A *harbour* \
               trades stone and logs for a breeding pair of *cattle*, *sheep*, *pigs* or *chickens*: pick it in the \
               harbour's depot, then put the pair in the gate. Cattle and sheep graze; pigs and chickens need feed.",
        ready: harbour_ready,
        done: |f, _| f.any_running(PASTURE_GATE),
    },
    SideHint {
        after: "Settlements",
        text: "Go fishing: *sea birds* circle where fish live. Craft a *Fishing Rod* from sticks and rope, \
               [Right-click] the water under the birds, and again when the float *dips*. Your first catch opens \
               research for a *Fishing Platform*, which nets fish by itself.",
        ready: always,
        done: |_, s| s.made.has(WHITE_FISH) || s.made.has(OILY_FISH),
    },
    SideHint {
        after: "Logic",
        text: "Let machines decide: take *Copper Wire* in hand, [Right-click] a *Sensor*, then the machine it should \
               switch, or another sensor set to *AND*, *OR* or *NOT*. A *Logic Bench* has sixteen small puzzles to \
               try it on.",
        ready: always,
        done: |f, _| f.has_signals(),
    },
];

/// The side tip on slag into sand (`SIDE_HINTS[SLAG_SIDE]`; older saves count it as taught: `lessons.rs`).
pub const SLAG_SIDE: usize = 3;
/// The food tip (`SIDE_HINTS[FOOD_SIDE]`, `FARM-FACE`): taught the first minute a town eats (`settlements/run.rs`), so
/// its `done` is never true by itself. Older worlds see it too: food is new to everyone in the farming update.
pub const FOOD_SIDE: usize = 4;
/// The fishing tip (`SIDE_HINTS[FISH_SIDE]`): a rod needs no tech, so it also shows to a player who comes near circling
/// sea birds before any town (`Game::scan_birds`, `api/fish.rs`).
pub const FISH_SIDE: usize = 7;
/// The food tip in a world without wild fields (`WorldGen::has_wild_fields`): its first seed comes from a harbour
/// (`settlements/perks/harbour`).
pub const FOOD_NO_WILD: &str =
    "A *harbour* trades stone and logs for starter crops. With a crop selected, [Right-click] grass to till, then again to sow. Deliver food to a town to reduce its upkeep.";
/// The food tip in a new normal world with a starter workers' hut (`HOME-START`): mentions the hut garden first.
pub const FOOD_HUT: &str =
    "Food: deliver it to a depot for an optional local discount. Grow *potatoes* from the hut's garden (or the wild field of *potatoes* by the first ruin): with a potato selected, [Right-click] grass to till, then again to sow.";

/// Returns the appropriate food side-tip text for this world's wild-field and starter-hut configuration.
pub fn food_side_text(has_wild: bool, has_hut: bool) -> &'static str {
    if !has_wild {
        FOOD_NO_WILD
    } else if has_hut {
        FOOD_HUT
    } else {
        SIDE_HINTS[FOOD_SIDE].text
    }
}

/// The side tips to show now, by the host's numbers (`SIDE_BASE` on): researched and not yet done. `taught` is
/// `Sim::taught`, which keeps a done tip done (`Sim::step_tips`).
pub fn side(f: &Factory, s: &Settlements, taught: u32) -> Vec<u32> {
    let open = |k: usize, h: &SideHint| {
        taught & (1 << (SIDE_BIT as usize + k)) == 0 && tech_done(f, h.after) && (h.ready)(f, s) && !(h.done)(f, s)
    };
    SIDE_HINTS.iter().enumerate().filter(|&(k, h)| open(k, h)).map(|(k, _)| (SIDE_BASE + k) as u32).collect()
}

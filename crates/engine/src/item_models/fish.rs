//! Item models for fishing (`FISH-HAND`): the two whole fish (a speckled cod, a silver herring) and the fishing rod;
//! and the Fish House's goods (`FOOD-FISH`): a crate of fillets, a can of oil, a sack of meal.
//! A fish lies along x, head at -x: a round body tapering to the tail, a darker back, a forked tail and fins. The rod
//! lies along x too, cork grip and brass reel at its butt. The rod's model is also the held one.

use crate::block::tex;
use crate::item::{self, ItemId};

use super::livestock::meal_sack;
use super::shapes::{bar_x, cone_x, cylinder};
use super::{part, turned, Part};

/// Speckled olive cod (bottom = -0.15): deep body, pale belly, three back fins, chin barbel, broad tail.
const WHITE_FISH_MODEL: [Part; 8] = [
    cone_x([0.0, 0.0, 0.0], 0.62, 0.30, 0.45, tex::SAND),
    cone_x([-0.02, -0.05, 0.0], 0.52, 0.2, 0.5, tex::PIGMENT_WHITE),
    turned([0.39, 0.0, 0.0], [0.16, 0.24, 0.03], 0.0, tex::SAND),
    turned([-0.12, 0.16, 0.0], [0.12, 0.06, 0.03], 0.0, tex::SAND),
    turned([0.0, 0.16, 0.0], [0.12, 0.05, 0.03], 0.0, tex::SAND),
    turned([0.12, 0.13, 0.0], [0.1, 0.05, 0.03], 0.0, tex::SAND),
    turned([-0.29, -0.09, 0.0], [0.03, 0.06, 0.02], 0.0, tex::PIGMENT_WHITE),
    turned([-0.22, 0.04, 0.0], [0.04, 0.04, 0.31], 0.0, tex::PIGMENT_BLACK),
];

/// Slim silver herring (bottom = -0.11): blue-grey back, one back fin, forked tail.
const OILY_FISH_MODEL: [Part; 6] = [
    cone_x([0.0, 0.0, 0.0], 0.58, 0.22, 0.4, tex::STEEL),
    cone_x([0.0, 0.05, 0.0], 0.52, 0.13, 0.4, tex::MAT_GUNMETAL),
    turned([0.34, 0.05, 0.0], [0.1, 0.07, 0.02], 0.0, tex::MAT_GUNMETAL),
    turned([0.34, -0.05, 0.0], [0.1, 0.07, 0.02], 0.0, tex::MAT_GUNMETAL),
    turned([0.0, 0.12, 0.0], [0.1, 0.05, 0.02], 0.0, tex::MAT_GUNMETAL),
    turned([-0.2, 0.02, 0.0], [0.035, 0.035, 0.23], 0.0, tex::PIGMENT_BLACK),
];

/// Fishing rod (bottom = -0.06): a long tapering wooden rod, a cork grip, a brass reel and a red tip.
const FISHING_ROD_MODEL: [Part; 5] = [
    cone_x([0.08, 0.0, 0.0], 0.84, 0.05, 0.4, tex::STICK),
    bar_x([-0.4, 0.0, 0.0], 0.2, 0.08, tex::STRAW),
    bar_x([-0.24, -0.03, 0.0], 0.06, 0.06, tex::MAT_BRASS),
    bar_x([0.47, 0.0, 0.0], 0.05, 0.03, tex::LAMP_RED),
    bar_x([-0.48, 0.0, 0.0], 0.03, 0.09, tex::MAT_GUNMETAL),
];

/// Timber fish crate of ice with three pale fillets laid across it (bottom = -0.20).
const FISH_FILLET_MODEL: [Part; 8] = [
    part([0.0, -0.15, 0.0], [0.76, 0.10, 0.60], tex::PLANKS),
    part([0.0, -0.04, 0.27], [0.76, 0.12, 0.06], tex::PLANKS),
    part([0.0, -0.04, -0.27], [0.76, 0.12, 0.06], tex::PLANKS),
    part([0.0, -0.05, 0.0], [0.66, 0.10, 0.48], tex::ICE),
    cone_x([0.02, 0.05, -0.15], 0.60, 0.15, 0.45, tex::FISH_FILLET),
    cone_x([-0.02, 0.06, 0.0], 0.62, 0.16, 0.45, tex::FISH_FILLET),
    cone_x([0.02, 0.05, 0.15], 0.60, 0.15, 0.45, tex::FISH_FILLET),
    part([0.0, 0.17, 0.0], [0.10, 0.06, 0.50], tex::MAT_BRASS),
];

/// Amber glass can of Fish Oil, steel base and brass cap (bottom = -0.36).
const FISH_OIL_MODEL: [Part; 5] = [
    cylinder([0.0, -0.33, 0.0], 0.44, 0.06, tex::STEEL),
    cylinder([0.0, -0.08, 0.0], 0.40, 0.44, tex::FISH_OIL),
    cylinder([0.0, 0.17, 0.0], 0.28, 0.06, tex::FISH_OIL),
    cylinder([0.0, 0.25, 0.0], 0.16, 0.10, tex::STEEL),
    cylinder([0.0, 0.33, 0.0], 0.20, 0.06, tex::MAT_BRASS),
];

const FISHMEAL_MODEL: [Part; 4] = meal_sack(tex::FISHMEAL, tex::STEEL);

pub(super) fn parts(id: ItemId) -> &'static [Part] {
    match id {
        item::WHITE_FISH => &WHITE_FISH_MODEL,
        item::OILY_FISH => &OILY_FISH_MODEL,
        item::FISHING_ROD => &FISHING_ROD_MODEL,
        item::FISH_FILLET => &FISH_FILLET_MODEL,
        item::FISH_OIL => &FISH_OIL_MODEL,
        item::FISHMEAL => &FISHMEAL_MODEL,
        _ => &[],
    }
}

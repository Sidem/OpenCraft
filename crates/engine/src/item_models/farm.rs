//! 3D item models for `FARM-FIELD` crops and the Mill's products (`item/later.rs`): every crop has a distinct,
//! immediately recognisable silhouette (sheaf, green pods, potatoes) rather than lookalike sacks. Round shapes use
//! `shapes::cylinder` / `bar_x`.

use crate::block::tex;
use crate::item::{self, ItemId};

use super::{part, shapes, Part};

/// Tall golden wheat sheaf: flared stalk base, cinched rope waist, and wide golden grain crown (bottom = -0.42).
const WHEAT: [Part; 5] = [
    shapes::cylinder([0.0, -0.26, 0.0], 0.42, 0.32, tex::STRAW),
    shapes::cylinder([0.0, -0.06, 0.0], 0.24, 0.14, tex::HANDLE),
    shapes::cylinder([0.0, 0.12, 0.0], 0.46, 0.26, tex::WHEAT_GRAIN),
    shapes::cylinder([-0.10, 0.31, 0.06], 0.22, 0.18, tex::WHEAT_GRAIN),
    shapes::cylinder([0.11, 0.30, -0.05], 0.20, 0.18, tex::WHEAT_GRAIN),
];

/// Trio of plump green soybean pods split open to reveal pale golden beans (bottom = -0.21).
const SOYBEANS: [Part; 5] = [
    shapes::bar_x([-0.02, -0.11, -0.15], 0.66, 0.20, tex::SOYBEANS),
    shapes::bar_x([0.06, -0.10, 0.13], 0.62, 0.20, tex::SOYBEANS),
    shapes::cylinder([-0.14, 0.03, -0.02], 0.16, 0.14, tex::VEG_PROTEIN),
    shapes::cylinder([0.05, 0.05, 0.02], 0.16, 0.14, tex::VEG_PROTEIN),
    shapes::cylinder([0.22, 0.03, -0.04], 0.15, 0.14, tex::VEG_PROTEIN),
];

/// Cluster of three rounded russet potatoes (bottom = -0.26).
const POTATO: [Part; 3] = [
    shapes::bar_x([-0.12, -0.12, -0.10], 0.42, 0.28, tex::POTATO),
    shapes::bar_x([0.16, -0.13, 0.12], 0.38, 0.26, tex::POTATO),
    shapes::bar_x([0.02, 0.05, 0.0], 0.34, 0.24, tex::POTATO),
];

/// Rectangular tied straw bale with twin twine bands (bottom = -0.30).
const STRAW: [Part; 3] = [
    part([0.0, -0.05, 0.0], [0.82, 0.48, 0.56], tex::STRAW),
    part([-0.22, -0.05, 0.0], [0.05, 0.50, 0.58], tex::HANDLE),
    part([0.22, -0.05, 0.0], [0.05, 0.50, 0.58], tex::HANDLE),
];

/// Tied ivory flour sack with crimson-brown tie cord and bright white top (bottom = -0.34).
const FLOUR: [Part; 4] = [
    shapes::cylinder([0.0, -0.06, 0.0], 0.56, 0.56, tex::FLOUR),
    shapes::cylinder([0.0, 0.18, 0.0], 0.40, 0.12, tex::HANDLE),
    shapes::cylinder([0.0, 0.26, 0.0], 0.44, 0.12, tex::FLOUR),
    part([0.0, -0.06, 0.27], [0.24, 0.22, 0.04], tex::WHEAT_GRAIN),
];

/// Open wooden feed tub heaped with toasted amber bran flakes (bottom = -0.23).
const BRAN: [Part; 3] = [
    shapes::cylinder([0.0, -0.08, 0.0], 0.62, 0.30, tex::PLANKS),
    shapes::cylinder([0.0, 0.08, 0.0], 0.54, 0.14, tex::BRAN),
    shapes::cylinder([0.0, 0.17, 0.0], 0.34, 0.10, tex::BRAN),
];

/// Glass bottle filled with bright golden-amber vegetable oil and cork stopper (bottom = -0.39).
const VEG_OIL: [Part; 4] = [
    shapes::cylinder([0.0, -0.14, 0.0], 0.42, 0.50, tex::VEG_OIL),
    shapes::cylinder([0.0, 0.14, 0.0], 0.26, 0.12, tex::FLASK_GLASS),
    shapes::cylinder([0.0, 0.25, 0.0], 0.16, 0.14, tex::FLASK_GLASS),
    shapes::cylinder([0.0, 0.35, 0.0], 0.14, 0.08, tex::HANDLE),
];

/// Pressed golden-tan vegetable protein bricks stacked neatly on a slatted pallet (bottom = -0.23).
const VEG_PROTEIN: [Part; 4] = [
    part([0.0, -0.19, 0.0], [0.70, 0.08, 0.54], tex::PLANKS),
    part([-0.17, -0.05, 0.0], [0.30, 0.20, 0.44], tex::VEG_PROTEIN),
    part([0.17, -0.05, 0.0], [0.30, 0.20, 0.44], tex::VEG_PROTEIN),
    part([0.0, 0.13, 0.0], [0.46, 0.18, 0.36], tex::VEG_PROTEIN),
];

/// Suspended horticultural LED Grow Light icon: ceiling canopy, twin steel hanger rods, ribbed aluminum hood,
/// status lamp, and glowing full-spectrum magenta diode strip underneath (bottom = -0.50).
const GROW_LIGHT_ICON: [Part; 6] = [
    part([0.0, 0.26, 0.0], [0.44, 0.10, 0.26], tex::MAT_GUNMETAL),
    part([-0.24, 0.08, 0.0], [0.06, 0.28, 0.06], tex::STEEL),
    part([0.24, 0.08, 0.0], [0.06, 0.28, 0.06], tex::STEEL),
    part([0.0, -0.14, 0.0], [0.88, 0.18, 0.50], tex::STEEL),
    part([0.32, -0.14, 0.26], [0.09, 0.09, 0.04], tex::LAMP_GREEN),
    part([0.0, -0.36, 0.0], [0.80, 0.28, 0.42], tex::GROW_DIODE),
];

/// Automated Farm Depot icon: concrete pad, open green-trimmed equipment bay roof on steel posts, and a bright
/// green-and-yellow mobile tractor/combine nose parked inside (bottom = -0.50).
const FARM_DEPOT_ICON: [Part; 12] = [
    part([0.0, -0.45, 0.0], [0.92, 0.10, 0.92], tex::CONCRETE),
    // Back steel posts + green-trimmed hangar roof
    part([-0.38, 0.0, -0.36], [0.10, 0.80, 0.10], tex::MAT_GUNMETAL),
    part([0.38, 0.0, -0.36], [0.10, 0.80, 0.10], tex::MAT_GUNMETAL),
    part([0.0, 0.40, -0.06], [0.92, 0.12, 0.78], tex::TRACTOR_GREEN),
    part([0.0, 0.47, -0.06], [0.84, 0.04, 0.70], tex::STEEL),
    // Mini tractor/combine parked in bay: chunky rubber tires, green body, glass cab, golden combine reel in front!
    shapes::bar_x([-0.26, -0.28, -0.06], 0.12, 0.28, tex::MAT_RUBBER),
    shapes::bar_x([0.26, -0.28, -0.06], 0.12, 0.28, tex::MAT_RUBBER),
    part([0.0, -0.18, -0.02], [0.42, 0.28, 0.46], tex::TRACTOR_GREEN),
    part([0.0, 0.04, -0.12], [0.34, 0.20, 0.26], tex::CAB_GLASS),
    part([0.0, -0.24, 0.24], [0.54, 0.14, 0.12], tex::WHEAT_GRAIN),
    shapes::bar_x([0.0, -0.24, 0.34], 0.64, 0.16, tex::MAT_BRASS),
    part([0.36, 0.34, 0.34], [0.09, 0.09, 0.06], tex::LAMP_GREEN),
];

/// Piped rotary Sprinkler icon: iron base flange, bright blue water manifold, tall steel riser, wide golden brass
/// twin rotary spray arms, and twin cyan water-jet arcs (bottom = -0.50).
const SPRINKLER_ICON: [Part; 9] = [
    part([0.0, -0.44, 0.0], [0.68, 0.12, 0.68], tex::MAT_GUNMETAL),
    shapes::cylinder([0.0, -0.24, 0.0], 0.44, 0.30, tex::PIPE_WATER),
    shapes::cylinder([0.0, 0.08, 0.0], 0.18, 0.36, tex::STEEL),
    shapes::cylinder([0.0, 0.29, 0.0], 0.26, 0.10, tex::MAT_BRASS),
    part([0.0, 0.36, 0.0], [0.76, 0.09, 0.11], tex::MAT_BRASS),
    part([-0.38, 0.40, 0.0], [0.11, 0.11, 0.11], tex::MAT_GUNMETAL),
    part([0.38, 0.40, 0.0], [0.11, 0.11, 0.11], tex::MAT_GUNMETAL),
    part([-0.42, 0.36, 0.22], [0.12, 0.12, 0.12], tex::PIPE_WATER),
    part([0.42, 0.36, -0.22], [0.12, 0.12, 0.12], tex::PIPE_WATER),
];

/// Iron-hooped wooden bucket heaped with pale silver-grey potash wood ash (bottom = -0.28).
const WOOD_ASH_ICON: [Part; 5] = [
    shapes::cylinder([0.0, -0.09, 0.0], 0.56, 0.38, tex::PLANKS),
    shapes::cylinder([0.0, -0.20, 0.0], 0.59, 0.05, tex::MAT_GUNMETAL),
    shapes::cylinder([0.0, 0.04, 0.0], 0.59, 0.05, tex::MAT_GUNMETAL),
    shapes::cylinder([0.0, 0.14, 0.0], 0.50, 0.14, tex::WOOD_ASH),
    shapes::cylinder([0.0, 0.23, 0.0], 0.30, 0.10, tex::WOOD_ASH),
];

/// Radiant Greenhouse Heater icon: twin cast-iron feet, brushed steel convector body, brass top grille,
/// status lamp, and 3 glowing orange-amber ceramic heating coil bars (bottom = -0.50).
const HEATER_ICON: [Part; 9] = [
    part([-0.30, -0.45, 0.0], [0.18, 0.10, 0.68], tex::MAT_GUNMETAL),
    part([0.30, -0.45, 0.0], [0.18, 0.10, 0.68], tex::MAT_GUNMETAL),
    part([0.0, -0.34, 0.0], [0.78, 0.12, 0.58], tex::MAT_GUNMETAL),
    part([0.0, 0.04, 0.0], [0.74, 0.64, 0.52], tex::STEEL),
    part([0.0, 0.42, 0.0], [0.68, 0.12, 0.46], tex::MAT_BRASS),
    part([0.28, 0.28, 0.28], [0.09, 0.09, 0.04], tex::LAMP_GREEN),
    part([0.0, -0.14, 0.28], [0.54, 0.09, 0.04], tex::LAMP_YELLOW),
    part([0.0, 0.02, 0.28], [0.54, 0.09, 0.04], tex::LAMP_YELLOW),
    part([0.0, 0.18, 0.28], [0.54, 0.09, 0.04], tex::LAMP_YELLOW),
];

pub(super) fn parts(item: ItemId) -> &'static [Part] {
    match item {
        item::WHEAT => &WHEAT,
        item::SOYBEANS => &SOYBEANS,
        item::POTATO => &POTATO,
        item::STRAW => &STRAW,
        item::FLOUR => &FLOUR,
        item::BRAN => &BRAN,
        item::VEG_OIL => &VEG_OIL,
        item::VEG_PROTEIN => &VEG_PROTEIN,
        item::FARM_DEPOT_ITEM => &FARM_DEPOT_ICON,
        item::SPRINKLER_ITEM => &SPRINKLER_ICON,
        item::GROW_LIGHT_ITEM => &GROW_LIGHT_ICON,
        item::WOOD_ASH => &WOOD_ASH_ICON,
        item::HEATER_ITEM => &HEATER_ICON,
        _ => &[],
    }
}

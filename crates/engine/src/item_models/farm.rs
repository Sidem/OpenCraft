//! 3D item models for `FARM-FIELD` crops and the Mill's products (`item/later.rs`): every crop has a distinct,
//! immediately recognisable silhouette (a sheaf of ears, pods and beans, potatoes) rather than lookalike sacks, and every
//! product the vessel it would come in (a tied sack, an open sack, a bottle, a tray, a pail).

use crate::block::tex;
use crate::item::{self, ItemId};

use super::shapes::{self, Build};
use super::{part, turned, Part};

/// One ear of wheat on its stalk at (x, z), its grain from `y` up (two parts).
const fn ear(x: f32, y: f32, z: f32) -> [Part; 2] {
    [
        shapes::frustum([x, y + 0.05, z], 0.05, 0.10, 1.7, tex::WHEAT_GRAIN),
        shapes::frustum([x, y + 0.19, z], 0.085, 0.18, 0.45, tex::WHEAT_GRAIN),
    ]
}

/// A sheaf of wheat: straw splayed at the foot, drawn in by a cord, fanning into ten ears (bottom = -0.42).
const WHEAT: [Part; 25] = Build::new()
    .with(shapes::frustum([0.0, -0.32, 0.0], 0.36, 0.20, 0.78, tex::STRAW))
    .with(shapes::frustum([0.0, -0.15, 0.0], 0.28, 0.14, 0.75, tex::STRAW))
    .with(shapes::cylinder([0.0, -0.055, 0.0], 0.23, 0.05, tex::HANDLE))
    .with(shapes::frustum([0.0, 0.015, 0.0], 0.21, 0.09, 1.4, tex::STRAW))
    .with(shapes::frustum([0.0, 0.10, 0.0], 0.294, 0.08, 1.2, tex::STRAW))
    .all(ear(-0.10, 0.12, -0.14))
    .all(ear(0.03, 0.15, -0.16))
    .all(ear(-0.16, 0.11, -0.03))
    .all(ear(-0.04, 0.19, -0.05))
    .all(ear(0.14, 0.12, -0.10))
    .all(ear(-0.12, 0.13, 0.09))
    .all(ear(0.06, 0.17, 0.03))
    .all(ear(0.16, 0.10, 0.04))
    .all(ear(-0.02, 0.11, 0.15))
    .all(ear(0.10, 0.09, 0.13))
    .done();

/// Three beans' bulges of a closed green pod along x (bottom of the pod at y - 0.08), with its stalk.
const fn pod(x: f32, y: f32, z: f32) -> [Part; 7] {
    [
        shapes::cone_x([x - 0.33, y, z], 0.10, 0.03, 3.0, tex::SOYBEANS),
        shapes::cone_x([x - 0.23, y, z], 0.10, 0.09, 1.8, tex::SOYBEANS),
        shapes::cone_x([x - 0.13, y, z], 0.10, 0.16, 0.7, tex::SOYBEANS),
        shapes::cone_x([x - 0.03, y, z], 0.10, 0.12, 1.5, tex::SOYBEANS),
        shapes::cone_x([x + 0.07, y, z], 0.10, 0.18, 0.67, tex::SOYBEANS),
        shapes::cone_x([x + 0.17, y, z], 0.10, 0.12, 1.4, tex::SOYBEANS),
        shapes::cone_x([x + 0.28, y, z], 0.12, 0.165, 0.2, tex::SOYBEANS),
    ]
}

/// Soybeans: a closed pod behind and three loose round beans before it, a second pod crossing (bottom = -0.16).
const SOYBEANS: [Part; 20] = Build::new()
    .all(pod(0.02, 0.02, -0.16))
    .all(pod(-0.04, -0.07, 0.03))
    .with(shapes::frustum([-0.17, -0.125, 0.22], 0.09, 0.07, 1.5, tex::VEG_PROTEIN))
    .with(shapes::frustum([-0.17, -0.055, 0.22], 0.135, 0.07, 0.5, tex::VEG_PROTEIN))
    .with(shapes::frustum([0.02, -0.125, 0.25], 0.09, 0.07, 1.5, tex::VEG_PROTEIN))
    .with(shapes::frustum([0.02, -0.055, 0.25], 0.135, 0.07, 0.5, tex::VEG_PROTEIN))
    .with(shapes::frustum([0.21, -0.125, 0.21], 0.09, 0.07, 1.5, tex::VEG_PROTEIN))
    .with(shapes::frustum([0.21, -0.055, 0.21], 0.135, 0.07, 0.5, tex::VEG_PROTEIN))
    .done();

/// Three plump potatoes lying every way, one on top (bottom = -0.24).
const POTATO: [Part; 12] = Build::new()
    .all(shapes::plump([-0.10, -0.10, -0.16], 0.44, 0.28, 0.3, (0.955, 0.296), tex::POTATO))
    .all(shapes::plump([0.0, -0.11, 0.17], 0.42, 0.26, 0.15, (0.989, 0.149), tex::POTATO))
    .all(shapes::plump([0.02, 0.09, 0.0], 0.38, 0.24, -0.6, (0.825, -0.565), tex::POTATO))
    .done();

/// A straw bale bound by two cords (bottom = -0.30).
const STRAW: [Part; 5] = [
    part([-0.315, -0.05, 0.0], [0.19, 0.48, 0.54], tex::STRAW),
    part([-0.205, -0.05, 0.0], [0.03, 0.50, 0.56], tex::HANDLE),
    part([0.0, -0.05, 0.0], [0.38, 0.48, 0.54], tex::STRAW),
    part([0.205, -0.05, 0.0], [0.03, 0.50, 0.56], tex::HANDLE),
    part([0.315, -0.05, 0.0], [0.19, 0.48, 0.54], tex::STRAW),
];

/// A tied white sack of flour with a wheat-gold print (bottom = -0.34).
const FLOUR: [Part; 7] = shapes::sack([0.0, -0.34, 0.0], 0.52, 0.68, tex::FLOUR, tex::WHEAT_GRAIN);

/// An open sack of bran, its rim rolled down, heaped with flakes (bottom = -0.23).
const BRAN: [Part; 6] = [
    shapes::frustum([0.0, -0.17, 0.0], 0.48, 0.12, 1.18, tex::SAND),
    shapes::cylinder([0.0, -0.05, 0.0], 0.57, 0.12, tex::SAND),
    shapes::cylinder([0.0, 0.045, 0.0], 0.64, 0.07, tex::SAND),
    shapes::frustum([0.0, 0.10, 0.0], 0.52, 0.05, 0.86, tex::BRAN),
    shapes::frustum([0.0, 0.155, 0.0], 0.45, 0.06, 0.66, tex::BRAN),
    shapes::frustum([0.0, 0.205, 0.0], 0.30, 0.04, 0.45, tex::BRAN),
];

/// A bottle of golden oil with a paper label, sloping shoulders and a cork (bottom = -0.39).
const VEG_OIL: [Part; 7] = [
    shapes::cylinder([0.0, -0.33, 0.0], 0.36, 0.12, tex::VEG_OIL),
    shapes::cylinder([0.0, -0.17, 0.0], 0.37, 0.20, tex::PIGMENT_WHITE),
    shapes::cylinder([0.0, -0.03, 0.0], 0.36, 0.08, tex::VEG_OIL),
    shapes::frustum([0.0, 0.07, 0.0], 0.36, 0.12, 0.42, tex::VEG_OIL),
    shapes::cylinder([0.0, 0.20, 0.0], 0.13, 0.14, tex::VEG_OIL),
    shapes::cylinder([0.0, 0.285, 0.0], 0.16, 0.03, tex::VEG_OIL),
    shapes::cylinder([0.0, 0.345, 0.0], 0.11, 0.09, tex::HANDLE),
];

/// A shallow wooden tray of vegetable protein chunks (bottom = -0.23).
const VEG_PROTEIN: [Part; 13] = Build::new()
    .with(part([0.0, -0.20, 0.0], [0.72, 0.06, 0.60], tex::PLANKS))
    .with(part([0.0, -0.12, -0.28], [0.72, 0.12, 0.04], tex::PLANKS))
    .with(part([-0.34, -0.12, 0.0], [0.04, 0.12, 0.52], tex::PLANKS))
    .all(shapes::pile(tex::VEG_PROTEIN))
    .with(part([0.0, -0.12, 0.28], [0.72, 0.12, 0.04], tex::PLANKS))
    .with(part([0.34, -0.12, 0.0], [0.04, 0.12, 0.52], tex::PLANKS))
    .done();

/// Grow Light icon, as it hangs: a ceiling plate, two rods, a flat hood and the violet diode board under it, set a
/// little proud of the hood so its light shows from above.
const GROW_LIGHT_ICON: [Part; 7] = [
    part([0.0, 0.30, 0.0], [0.42, 0.08, 0.24], tex::MAT_GUNMETAL),
    part([-0.24, 0.08, 0.0], [0.05, 0.40, 0.05], tex::MAT_METAL),
    part([0.0, -0.26, 0.0], [0.94, 0.07, 0.60], tex::GROW_DIODE),
    part([0.0, -0.17, 0.0], [0.84, 0.11, 0.48], tex::MAT_METAL),
    part([0.0, -0.10, 0.0], [0.60, 0.04, 0.26], tex::MAT_GUNMETAL),
    part([0.24, 0.06, 0.0], [0.05, 0.36, 0.05], tex::MAT_METAL),
    part([0.33, -0.16, 0.25], [0.07, 0.05, 0.03], tex::LAMP_GREEN),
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

/// Sprinkler icon: base flange, blue water body, steel riser, a brass spray arm on its head and the drops it throws.
const SPRINKLER_ICON: [Part; 16] = [
    part([0.0, -0.45, 0.0], [0.60, 0.10, 0.60], tex::MAT_GUNMETAL),
    shapes::cylinder([0.0, -0.26, 0.0], 0.38, 0.28, tex::PIPE_WATER),
    shapes::frustum([0.0, -0.08, 0.0], 0.34, 0.08, 0.5, tex::MAT_GUNMETAL),
    shapes::cylinder([0.0, 0.10, 0.0], 0.15, 0.30, tex::MAT_METAL),
    turned([-0.40, 0.31, -0.08], [0.06, 0.06, 0.06], 0.5, tex::ICE),
    turned([-0.46, 0.20, -0.10], [0.05, 0.05, 0.05], 0.9, tex::ICE),
    turned([-0.47, 0.05, -0.12], [0.04, 0.04, 0.04], 0.2, tex::ICE),
    part([-0.29, 0.31, 0.0], [0.08, 0.10, 0.09], tex::MAT_GUNMETAL),
    shapes::bar_x([-0.13, 0.31, 0.0], 0.26, 0.07, tex::MAT_BRASS),
    shapes::cylinder([0.0, 0.31, 0.0], 0.22, 0.12, tex::MAT_BRASS),
    shapes::cylinder([0.0, 0.39, 0.0], 0.10, 0.04, tex::MAT_GUNMETAL),
    shapes::bar_x([0.17, 0.31, 0.0], 0.20, 0.07, tex::MAT_BRASS),
    part([0.29, 0.31, 0.0], [0.08, 0.10, 0.09], tex::MAT_GUNMETAL),
    turned([0.40, 0.31, 0.08], [0.06, 0.06, 0.06], 0.5, tex::ICE),
    turned([0.46, 0.20, 0.10], [0.05, 0.05, 0.05], 0.9, tex::ICE),
    turned([0.47, 0.05, 0.12], [0.04, 0.04, 0.04], 0.2, tex::ICE),
];

/// A steel pail of pale ash, heaped over its rim, with its bail standing (bottom = -0.28).
const WOOD_ASH_ICON: [Part; 9] = [
    shapes::frustum([0.0, -0.18, 0.0], 0.42, 0.20, 1.15, tex::MAT_METAL),
    shapes::cylinder([0.0, -0.07, 0.0], 0.495, 0.02, tex::MAT_GUNMETAL),
    shapes::frustum([0.0, 0.005, 0.0], 0.48, 0.13, 1.15, tex::MAT_METAL),
    part([-0.285, 0.16, 0.0], [0.025, 0.28, 0.03], tex::MAT_GUNMETAL),
    shapes::cylinder([0.0, 0.08, 0.0], 0.59, 0.03, tex::MAT_METAL),
    shapes::frustum([0.0, 0.12, 0.0], 0.50, 0.06, 0.74, tex::WOOD_ASH),
    shapes::frustum([0.0, 0.175, 0.0], 0.36, 0.05, 0.4, tex::WOOD_ASH),
    part([0.285, 0.16, 0.0], [0.025, 0.28, 0.03], tex::MAT_GUNMETAL),
    shapes::bar_x([0.0, 0.30, 0.0], 0.60, 0.045, tex::HANDLE),
];

/// Greenhouse Heater icon: cast feet, a steel cabinet, a slatted vent on top, a status lamp and three glowing coils
/// behind the open front.
const HEATER_ICON: [Part; 14] = [
    part([-0.30, -0.46, 0.0], [0.16, 0.08, 0.68], tex::MAT_GUNMETAL),
    part([0.30, -0.46, 0.0], [0.16, 0.08, 0.68], tex::MAT_GUNMETAL),
    part([0.0, -0.36, 0.0], [0.80, 0.12, 0.60], tex::MAT_GUNMETAL),
    part([0.0, 0.03, 0.0], [0.76, 0.66, 0.54], tex::MAT_METAL),
    part([0.0, 0.0, 0.272], [0.62, 0.46, 0.01], tex::MAT_GUNMETAL),
    shapes::bar_x([0.0, -0.13, 0.29], 0.56, 0.06, tex::LAMP_YELLOW),
    shapes::bar_x([0.0, 0.0, 0.29], 0.56, 0.06, tex::LAMP_YELLOW),
    shapes::bar_x([0.0, 0.13, 0.29], 0.56, 0.06, tex::LAMP_YELLOW),
    part([0.31, 0.31, 0.28], [0.06, 0.05, 0.03], tex::LAMP_GREEN),
    part([0.0, 0.37, 0.0], [0.66, 0.02, 0.44], tex::MAT_GUNMETAL),
    part([-0.24, 0.40, 0.0], [0.07, 0.04, 0.44], tex::MAT_BRASS),
    part([-0.08, 0.40, 0.0], [0.07, 0.04, 0.44], tex::MAT_BRASS),
    part([0.08, 0.40, 0.0], [0.07, 0.04, 0.44], tex::MAT_BRASS),
    part([0.24, 0.40, 0.0], [0.07, 0.04, 0.44], tex::MAT_BRASS),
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

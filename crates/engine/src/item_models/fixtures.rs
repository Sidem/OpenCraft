//! 3D item models for wall ladders and 1×2 flat doors (oak, iron, and all nine other woods) so hotbar
//! icons, dropped items, and first-person held items look like real flat ladders and 1×2 doors.

use crate::block::{self, tex, BED, IRON_DOOR, LADDER, OTHER_WOODS, WOOD_DOOR};
use crate::item::ItemId;

use super::{part, Part};

/// Flat wooden ladder: two upright side rails and four evenly spaced hardwood rungs.
const LADDER_MODEL: [Part; 6] = [
    part([-0.28, 0.0, 0.0], [0.09, 0.96, 0.08], tex::PLANKS),
    part([0.28, 0.0, 0.0], [0.09, 0.96, 0.08], tex::PLANKS),
    part([0.0, -0.34, 0.0], [0.48, 0.07, 0.06], tex::HANDLE),
    part([0.0, -0.11, 0.0], [0.48, 0.07, 0.06], tex::HANDLE),
    part([0.0, 0.12, 0.0], [0.48, 0.07, 0.06], tex::HANDLE),
    part([0.0, 0.35, 0.0], [0.48, 0.07, 0.06], tex::HANDLE),
];

/// Builds a tall 1×2-proportioned flat wooden door model from `(frame_tex, panel_tex)`.
const fn wood_door_model(frame: u16, panel: u16) -> [Part; 11] {
    [
        // Outer stiles (left & right).
        part([-0.22, 0.0, 0.0], [0.08, 0.96, 0.08], frame),
        part([0.22, 0.0, 0.0], [0.08, 0.96, 0.08], frame),
        // Bottom, middle lock, and top rails.
        part([0.0, -0.43, 0.0], [0.36, 0.10, 0.08], frame),
        part([0.0, -0.02, 0.0], [0.36, 0.10, 0.08], frame),
        part([0.0, 0.43, 0.0], [0.36, 0.10, 0.08], frame),
        // Recessed lower panel + center stile.
        part([0.0, -0.225, 0.0], [0.36, 0.31, 0.045], panel),
        part([0.0, -0.225, 0.0], [0.04, 0.31, 0.065], frame),
        // Upper window mullions (2×2 cross) + iron hinges & brass knob at waist height.
        part([0.0, 0.205, 0.0], [0.04, 0.35, 0.06], frame),
        part([0.0, 0.205, 0.0], [0.36, 0.04, 0.06], frame),
        part([-0.20, 0.26, 0.0], [0.10, 0.05, 0.095], tex::MAT_GUNMETAL),
        part([0.19, -0.02, 0.0], [0.07, 0.07, 0.13], tex::MAT_BRASS),
    ]
}

const OAK_DOOR_MODEL: [Part; 11] = wood_door_model(tex::WOOD_FLOOR, tex::PLANKS);

/// Tall 1×2-proportioned flat iron door with riveted steel panel and barred upper viewport.
const IRON_DOOR_MODEL: [Part; 11] = [
    part([-0.22, 0.0, 0.0], [0.08, 0.96, 0.08], tex::MAT_GUNMETAL),
    part([0.22, 0.0, 0.0], [0.08, 0.96, 0.08], tex::MAT_GUNMETAL),
    part([0.0, -0.43, 0.0], [0.36, 0.10, 0.08], tex::MAT_GUNMETAL),
    part([0.0, 0.0, 0.0], [0.36, 0.14, 0.08], tex::MAT_GUNMETAL),
    part([0.0, 0.43, 0.0], [0.36, 0.10, 0.08], tex::MAT_GUNMETAL),
    part([0.0, -0.225, 0.0], [0.36, 0.31, 0.05], tex::MAT_METAL),
    part([0.0, -0.225, 0.0], [0.36, 0.05, 0.07], tex::MAT_GUNMETAL),
    part([0.0, 0.17, 0.0], [0.36, 0.035, 0.045], tex::MAT_GUNMETAL),
    part([0.0, 0.29, 0.0], [0.36, 0.035, 0.045], tex::MAT_GUNMETAL),
    part([0.0, 0.23, 0.0], [0.04, 0.30, 0.05], tex::MAT_GUNMETAL),
    part([0.19, -0.02, 0.0], [0.07, 0.07, 0.13], tex::MAT_METAL),
];

const OTHER_WOOD_DOORS: [[Part; 11]; OTHER_WOODS] = {
    let mut out = [OAK_DOOR_MODEL; OTHER_WOODS];
    let mut w = 0;
    while w < OTHER_WOODS {
        let p = block::tex::TREE_LAYERS_END + 4 * w as u16;
        out[w] = wood_door_model(p + 1, p);
        w += 1;
    }
    out
};

/// 2×1×1 sculpted timber-and-wool bed model (scaled to fit the item cube, resting on its legs at `y = -0.30`).
const BED_MODEL: [Part; 12] = [
    // 4 dark-wood corner posts (head taller, foot shorter).
    part([-0.20, -0.06, -0.44], [0.055, 0.48, 0.055], tex::TORCH_WOOD),
    part([0.20, -0.06, -0.44], [0.055, 0.48, 0.055], tex::TORCH_WOOD),
    part([-0.20, -0.15, 0.44], [0.055, 0.30, 0.055], tex::TORCH_WOOD),
    part([0.20, -0.15, 0.44], [0.055, 0.30, 0.055], tex::TORCH_WOOD),
    // Bedframe side rails & plank base.
    part([-0.20, -0.19, 0.0], [0.04, 0.08, 0.88], tex::TORCH_WOOD),
    part([0.20, -0.19, 0.0], [0.04, 0.08, 0.88], tex::TORCH_WOOD),
    // Headboard & footboard panels.
    part([0.0, -0.02, -0.44], [0.38, 0.34, 0.04], tex::PLANKS),
    part([0.0, -0.12, 0.44], [0.38, 0.16, 0.04], tex::PLANKS),
    // Plush cream wool mattress.
    part([0.0, -0.12, 0.0], [0.39, 0.11, 0.85], tex::WOOL_FLEECE),
    // Plump linen pillow at the head.
    part([0.0, -0.04, -0.31], [0.32, 0.075, 0.18], tex::LINEN),
    // Warm terracotta quilt blanket & crisp folded linen cuff.
    part([0.0, -0.085, 0.12], [0.42, 0.08, 0.62], tex::TERRACOTTA),
    part([0.0, -0.06, -0.17], [0.43, 0.045, 0.10], tex::LINEN),
];

pub(super) fn parts(item: ItemId) -> &'static [Part] {
    let Some(b) = item.places() else { return &[] };
    match b {
        LADDER => &LADDER_MODEL,
        BED => &BED_MODEL,
        WOOD_DOOR => &OAK_DOOR_MODEL,
        IRON_DOOR => &IRON_DOOR_MODEL,
        _ => match block::wood_block(b) {
            Some((w, 2)) => &OTHER_WOOD_DOORS[w],
            _ => &[],
        },
    }
}

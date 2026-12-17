//! The looks of a texture layer: which layers draw the same thing painted another way. Presentation only: the core
//! never sees them.
//!
//! Six looks: every layer in `WITH_LOOKS` (the natural ground, rocks and ores, and plain concrete) has five more
//! paintings of itself, so a large floor, wall or hillside of one block never shows one tile repeating. The terrain
//! shader (`web/src/render/turn-glsl.ts`) picks one of the six for every block face from a hash of its cell and side,
//! then turns it as `turn.rs` allows; the mesher never sees the choice, so greedy quads stay merged. The new layers are
//! stored in `WITH_LOOKS` order from `tex::LOOKS_FIRST` (`others`); the art pack paints them (`tools/art/registry.py`
//! `LOOKS`, shipped lossy).
//!
//! Alternates, the older scheme: the layers in `WITH_ALTERNATES` have three more looks each, stored in that order from
//! `tex::FIRST_ALT`. The mesher picks the leaves' per block (`picked_per_block`); the ores', limestone's and quartz's
//! serve as the first three of their six looks instead.
//!
//! `textures` draws every extra look with its base's pattern and the look's number (`look`). To give a layer six looks:
//! append it to `WITH_LOOKS` (only a layer `turn.rs` turns, so its look has no direction or only a level one) and
//! append its five paintings to the art pack's `LOOKS`; its new layers land at the end (`tex::COUNT` grows).

use super::tex;

#[cfg(test)]
mod tests;

/// How many alternates a layer with any has.
pub const ALTERNATES: u16 = 3;
/// The layers with alternates, in the order their alternates are stored.
pub const WITH_ALTERNATES: [u16; 6] =
    [tex::COAL_ORE, tex::IRON_ORE, tex::COPPER_ORE, tex::LIMESTONE, tex::QUARTZ_ORE, tex::LEAVES];

/// How many looks a layer in `WITH_LOOKS` has, its own included.
pub const LOOKS: u16 = 6;
/// The layers with six looks, in the order their new layers are stored.
pub const WITH_LOOKS: [u16; 35] = [
    tex::STONE,
    tex::DIRT,
    tex::GRASS_TOP,
    tex::GRASS_SIDE,
    tex::SAND,
    tex::RUSTY_SOIL,
    tex::DARK_SOIL,
    tex::GREEN_SOIL,
    tex::PALE_SOIL,
    tex::RUSTY_GRASS_TOP,
    tex::DARK_GRASS_TOP,
    tex::GREEN_GRASS_TOP,
    tex::PALE_GRASS_TOP,
    tex::RUSTY_GRASS_SIDE,
    tex::DARK_GRASS_SIDE,
    tex::GREEN_GRASS_SIDE,
    tex::PALE_GRASS_SIDE,
    tex::RUSTY_SAND,
    tex::DARK_SAND,
    tex::GREEN_SAND,
    tex::PALE_SAND,
    tex::BEDROCK,
    tex::SPENT_ROCK,
    tex::GRANITE,
    tex::SANDSTONE,
    tex::BASALT,
    tex::LIMESTONE,
    tex::COAL_ORE,
    tex::IRON_ORE,
    tex::COPPER_ORE,
    tex::QUARTZ_ORE,
    tex::BAUXITE_ORE,
    tex::OIL_SAND,
    tex::URANIUM_ORE,
    tex::CONCRETE,
];

/// Layers the six looks add from `tex::LOOKS_FIRST`: five a layer, less the alternates it already has.
pub const NEW_LAYERS: usize = new_layers();

/// The first of `layer`'s alternates, or 0 when it has none.
pub const fn alternates(layer: u16) -> u16 {
    let mut i = 0;
    while i < WITH_ALTERNATES.len() {
        if WITH_ALTERNATES[i] == layer {
            return tex::FIRST_ALT + i as u16 * ALTERNATES;
        }
        i += 1;
    }
    0
}

/// The first alternate the mesher picks per block for `layer`, or 0: only a layer without six looks (the leaves).
pub const fn picked_per_block(layer: u16) -> u16 {
    if listed(&WITH_LOOKS, layer) {
        0
    } else {
        alternates(layer)
    }
}

/// `layer`'s five other looks in order, or all 0 when it has one look.
pub const fn others(layer: u16) -> [u16; 5] {
    let mut next = tex::LOOKS_FIRST;
    let mut i = 0;
    while i < WITH_LOOKS.len() {
        let (base, alt) = (WITH_LOOKS[i], alternates(WITH_LOOKS[i]));
        let own = if alt == 0 { 0 } else { ALTERNATES };
        if base == layer {
            let mut out = [0u16; 5];
            let mut k = 0;
            while k < 5 {
                out[k] = if (k as u16) < own { alt + k as u16 } else { next + k as u16 - own };
                k += 1;
            }
            return out;
        }
        next += LOOKS - 1 - own;
        i += 1;
    }
    [0; 5]
}

/// The layer whose pattern `layer` draws and which look of it this is (0 = the layer itself).
pub const fn look(layer: u16) -> (u16, u16) {
    let end = tex::FIRST_ALT + WITH_ALTERNATES.len() as u16 * ALTERNATES;
    if layer >= tex::FIRST_ALT && layer < end {
        let i = layer - tex::FIRST_ALT;
        return (WITH_ALTERNATES[(i / ALTERNATES) as usize], i % ALTERNATES + 1);
    }
    let mut next = tex::LOOKS_FIRST;
    let mut i = 0;
    while i < WITH_LOOKS.len() && layer >= next {
        let own = if alternates(WITH_LOOKS[i]) == 0 { 0 } else { ALTERNATES };
        let count = LOOKS - 1 - own;
        if layer < next + count {
            return (WITH_LOOKS[i], own + 1 + layer - next);
        }
        next += count;
        i += 1;
    }
    (layer, 0)
}

/// What the host uploads (`Game::texture_looks`): `others` of every layer of the array in turn, five words each.
pub fn table() -> Vec<u16> {
    (0..tex::COUNT as u16).flat_map(others).collect()
}

const fn new_layers() -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < WITH_LOOKS.len() {
        n += (LOOKS - 1) as usize - if alternates(WITH_LOOKS[i]) == 0 { 0 } else { ALTERNATES as usize };
        i += 1;
    }
    n
}

const fn listed(list: &[u16], layer: u16) -> bool {
    let mut i = 0;
    while i < list.len() {
        if list[i] == layer {
            return true;
        }
        i += 1;
    }
    false
}

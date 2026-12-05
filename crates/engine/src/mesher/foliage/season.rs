//! Seasonal phenology for every tree species, grass, ground cover and fallen leaf litter (SEASON-TREES).
//!
//! Presentation only: driven purely by [`crate::daytime::year_fraction`] (a pure function of the core tick), so
//! co-op peers agree without saved state and nothing ever remeshes as seasons pass. Each species owns one cyclic
//! keyframe row in `phenology.rs` (`0.0` spring day 1, `0.25` summer, `0.50` autumn, `0.75` winter); [`pack_foliage`]
//! and [`pack_ground`] evaluate the current year fraction into flat float slices the WebGL2 renderer uploads as
//! uniforms each frame.
//!
//! Invariants: evergreen species (pine, redwood, eucalyptus, palm, bamboo) always report `cover = 1.0` and
//! `litter_cover = 0.0`; ore-indicator plants are never tagged in [`season_layers`] so they stay readable year-round.
//! To add a species: append a `SPECIES_*` id, add a match arm in [`species_of`], and append its row in `phenology.rs`.

use super::phenology::SPECIES;
use crate::block::{
    tex, BlockId, ACACIA_LEAVES, BAMBOO_LEAVES, BAOBAB_LEAVES, BIRCH_LEAVES, CHERRY_BLOSSOM, EUCALYPTUS_LEAVES,
    PALM_FRONDS, PINE_LEAVES, REDWOOD_NEEDLES,
};

pub const SPECIES_COUNT: usize = 10;
pub const SPECIES_OAK: u8 = 0;
pub const SPECIES_BIRCH: u8 = 1;
pub const SPECIES_PINE: u8 = 2;
pub const SPECIES_CHERRY: u8 = 3;
pub const SPECIES_PALM: u8 = 4;
pub const SPECIES_BAOBAB: u8 = 5;
pub const SPECIES_ACACIA: u8 = 6;
pub const SPECIES_REDWOOD: u8 = 7;
pub const SPECIES_EUCALYPTUS: u8 = 8;
pub const SPECIES_BAMBOO: u8 = 9;

/// Layer-role bits in [`season_layers`] (2 bits per texture layer, up to 2048 layers, matching `block/turn.rs`).
#[cfg(test)]
pub const ROLE_NONE: u32 = 0;
pub const ROLE_GRASS: u32 = 1;
pub const ROLE_WOODLAND: u32 = 2;
pub const ROLE_FLOWER: u32 = 3;

/// Floats per species in [`pack_foliage`]: `leafA` (4), `leafB` (4), `litter` (4).
pub const FOLIAGE_FLOATS: usize = SPECIES_COUNT * 12;
/// Floats in [`pack_ground`]: `grass` (4), `woodland` (4), `flags` (4).
pub const GROUND_FLOATS: usize = 12;

/// Maps any leaf block to its species index `0..SPECIES_COUNT`. Unknown leaf blocks fall back to oak.
#[inline]
pub const fn species_of(b: BlockId) -> u8 {
    match b {
        BIRCH_LEAVES => SPECIES_BIRCH,
        PINE_LEAVES => SPECIES_PINE,
        CHERRY_BLOSSOM => SPECIES_CHERRY,
        PALM_FRONDS => SPECIES_PALM,
        BAOBAB_LEAVES => SPECIES_BAOBAB,
        ACACIA_LEAVES => SPECIES_ACACIA,
        REDWOOD_NEEDLES => SPECIES_REDWOOD,
        EUCALYPTUS_LEAVES => SPECIES_EUCALYPTUS,
        BAMBOO_LEAVES => SPECIES_BAMBOO,
        _ => SPECIES_OAK,
    }
}

/// Whether `b` is a deciduous or dry-season-shedding leaf block that drops fallen litter onto the ground below.
#[inline]
pub const fn sheds_litter(b: BlockId) -> bool {
    matches!(b, crate::block::LEAVES | BIRCH_LEAVES | CHERRY_BLOSSOM | BAOBAB_LEAVES | ACACIA_LEAVES)
}

/// Evaluated seasonal state for one tree species at a given year fraction.
#[derive(Clone, Copy, Debug)]
pub struct SpeciesLook {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub mix: f32,
    pub cover: f32,
    pub litter_col: [f32; 3],
    pub litter_cover: f32,
}

/// Evaluates species `species` (`0..SPECIES_COUNT`) at `year` in `[0, 1)`.
pub fn species_look(species: usize, year: f32) -> SpeciesLook {
    let p = &SPECIES[species.min(SPECIES_COUNT - 1)];
    let y = year.rem_euclid(1.0);
    let (c0, c1, u) = bracket(p.crown, y, |k| k.t);
    let a = lerp3(c0.a, c1.a, u);
    let b = lerp3(c0.b, c1.b, u);
    let mix = lerp(c0.mix, c1.mix, u);
    let cover = lerp(c0.cover, c1.cover, u);
    let (litter_col, litter_cover) = if p.litter.is_empty() {
        ([0.0; 3], 0.0)
    } else {
        let (l0, l1, lu) = bracket(p.litter, y, |k| k.t);
        let col = if l0.col[0] < 0.0 || l1.col[0] < 0.0 { [-1.0, 0.0, 0.0] } else { lerp3(l0.col, l1.col, lu) };
        (col, lerp(l0.cover, l1.cover, lu))
    };
    SpeciesLook { a, b, mix, cover, litter_col, litter_cover }
}

/// Packs all species' seasonal uniforms at `year` into [`FOLIAGE_FLOATS`] floats:
/// `leafA[10]` (40), `leafB[10]` (40), `litter[10]` (40). Target colours are pre-divided by `mid_lum`.
pub fn pack_foliage(year: f32) -> [f32; FOLIAGE_FLOATS] {
    let mut out = [0.0f32; FOLIAGE_FLOATS];
    for (s, p) in SPECIES.iter().enumerate() {
        let look = species_look(s, year);
        let inv = 1.0 / p.mid_lum;
        let ia = s * 4;
        out[ia..ia + 4].copy_from_slice(&[look.a[0] * inv, look.a[1] * inv, look.a[2] * inv, look.mix]);
        let ib = SPECIES_COUNT * 4 + s * 4;
        out[ib..ib + 4].copy_from_slice(&[look.b[0] * inv, look.b[1] * inv, look.b[2] * inv, look.cover]);
        let il = SPECIES_COUNT * 8 + s * 4;
        let lit = if look.litter_col[0] < 0.0 {
            [-1.0, 0.0, 0.0, look.litter_cover]
        } else {
            [look.litter_col[0] * inv, look.litter_col[1] * inv, look.litter_col[2] * inv, look.litter_cover]
        };
        out[il..il + 4].copy_from_slice(&lit);
    }
    out
}

/// Evaluates seasonal grass tint, woodland-fern/reed tint, spring budding flag, wildflower cover, and 3D grass height
/// & density at `year`. Layout (12 floats = 3 `vec4`s):
/// `[grass.rgb, 1, woodland.rgb, 1, budding, flower_cover, grass_height, grass_density]`.
pub fn pack_ground(year: f32) -> [f32; GROUND_FLOATS] {
    #[derive(Clone, Copy)]
    struct Gk {
        t: f32,
        grass: [f32; 3],
        wood: [f32; 3],
        bud: f32,
        flowers: f32,
        gh: f32,
        gd: f32,
    }
    const fn gk(t: f32, grass: [f32; 3], wood: [f32; 3], bud: f32, flowers: f32, gh: f32, gd: f32) -> Gk {
        Gk { t, grass, wood, bud, flowers, gh, gd }
    }
    const KEYS: [Gk; 7] = [
        gk(0.00, [0.95, 1.07, 0.88], [0.95, 1.07, 0.88], 1.0, 0.65, 0.72, 0.76),
        gk(0.12, [0.94, 1.11, 0.85], [0.94, 1.10, 0.86], 0.25, 1.00, 1.12, 1.00),
        gk(0.30, [1.00, 1.00, 1.00], [1.00, 1.00, 1.00], 0.0, 1.00, 1.06, 1.00),
        gk(0.46, [1.10, 1.01, 0.78], [1.08, 0.98, 0.74], 0.0, 0.92, 0.96, 0.92),
        gk(0.64, [1.14, 0.94, 0.66], [1.18, 0.88, 0.54], 0.0, 0.22, 0.78, 0.72),
        gk(0.82, [0.95, 0.87, 0.73], [0.86, 0.74, 0.58], 0.0, 0.00, 0.42, 0.38),
        gk(0.94, [0.94, 0.90, 0.77], [0.88, 0.80, 0.64], 1.0, 0.00, 0.46, 0.44),
    ];
    let (k0, k1, u) = bracket(&KEYS, year.rem_euclid(1.0), |k| k.t);
    let (g, w) = (lerp3(k0.grass, k1.grass, u), lerp3(k0.wood, k1.wood, u));
    [
        g[0],
        g[1],
        g[2],
        1.0,
        w[0],
        w[1],
        w[2],
        1.0,
        lerp(k0.bud, k1.bud, u),
        lerp(k0.flowers, k1.flowers, u),
        lerp(k0.gh, k1.gh, u),
        lerp(k0.gd, k1.gd, u),
    ]
}

/// Packed 2-bit seasonal role per texture layer (128 `u32` words = 2048 layers, same layout as `block::turn::MASK`).
/// Ore-indicator layers keep `ROLE_NONE` so they remain recognisable year-round.
pub fn season_layers() -> Vec<u32> {
    let mut mask = vec![0u32; 128];
    let mut set = |l: u16, r: u32| mask[usize::from(l) >> 4] |= (r & 3) << ((usize::from(l) & 15) * 2);
    for l in [tex::GRASS_TOP, tex::GRASS_SIDE, tex::GRASS_TUFT] {
        set(l, ROLE_GRASS);
    }
    for l in tex::RUSTY_GRASS_TOP..=tex::PALE_GRASS_SIDE {
        set(l, ROLE_GRASS);
    }
    for l in [tex::FERN, tex::REED] {
        set(l, ROLE_WOODLAND);
    }
    for l in [tex::DAISY, tex::POPPY, tex::BLUEBELL] {
        set(l, ROLE_FLOWER);
    }
    mask
}

/// Finds the cyclic keyframe pair bracketing `y` in `[0, 1)` and returns `(prev, next, smoothstep_t)`.
fn bracket<T: Copy>(keys: &[T], y: f32, time: impl Fn(&T) -> f32) -> (T, T, f32) {
    let n = keys.len();
    if n <= 1 {
        return (keys[0], keys[0], 0.0);
    }
    let i = keys.iter().rposition(|k| time(k) <= y).unwrap_or(n - 1);
    let j = (i + 1) % n;
    let (t0, mut t1, mut yy) = (time(&keys[i]), time(&keys[j]), y);
    if t1 <= t0 {
        t1 += 1.0;
        if yy < t0 {
            yy += 1.0;
        }
    }
    let t = ((yy - t0) / (t1 - t0).max(1e-5)).clamp(0.0, 1.0);
    (keys[i], keys[j], t * t * (3.0 - 2.0 * t))
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

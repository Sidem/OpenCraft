//! Where the fishing grounds are (`FISH-GROUND`): a pure function of the world seed and a column, read from the
//! generated terrain, so every world gets grounds without a generator version and without editing a block.
//!
//! Fish live in irregular patches of sea at least [`MIN_DEPTH`] deep, where a slow noise field is above
//! [`PATCH_CUT`]. Each patch column belongs to the ground of the nearest anchor (one per [`CELL`]² square, jittered)
//! after a gentle warp, so grounds meet along wavy lines. A ground is the fish stock of all its patch columns; its
//! size is counted on a lattice every [`STRIDE`] blocks ([`Layout::survey`]), and too small a one is no ground.
//!
//! Invariants: no state, no chunk reads; the same seed and column give the same answer on every peer. To tune: the
//! constants below (changing them moves every world's grounds, and a fished stock keeps its record by ground id).

use crate::math::{hash2, unit};
use crate::noise::Perlin;
use crate::worldgen::{WorldGen, SEA_LEVEL};

/// Side of the square that holds one ground's anchor, in blocks.
pub const CELL: i32 = 256;
/// Spacing of the lattice a ground is counted on, in blocks (each sample stands for `STRIDE²` cells).
pub const STRIDE: i32 = 8;
/// How far an anchor may sit from its square's centre.
const JITTER: i32 = 72;
/// Wavy borders: how far a column is pushed before finding its nearest anchor, and the push's scale.
const WARP: f64 = 44.0;
const WARP_SCALE: f64 = 190.0;
/// Patches: the noise's scale and the value above which fish live.
const PATCH_SCALE: f64 = 110.0;
const PATCH_CUT: f64 = -0.05;
/// Shallower water (beaches, puddles) holds no ground.
pub const MIN_DEPTH: i32 = 3;
/// Fewer lattice samples than this make no ground (12 × 64 = 768 cells).
const MIN_SAMPLES: u32 = 12;
/// Where sea birds gather over a ground: its best patch spots, at least this far apart.
pub const HOTSPOTS: usize = 3;
const HOTSPOT_GAP: i32 = 48;

/// What one ground's lattice holds ([`Layout::survey`]).
pub struct Survey {
    /// Lattice samples in its patches, and their summed depth.
    pub samples: u32,
    pub depth_sum: u32,
    /// Its best patch spots (highest patch noise, [`HOTSPOT_GAP`] apart), best first.
    pub hot: Vec<(i32, i32)>,
}

/// The noise fields of one seed.
pub struct Layout {
    seed: u32,
    warp_x: Perlin,
    warp_z: Perlin,
    patch: Perlin,
}

impl Layout {
    pub fn new(seed: u32) -> Layout {
        let s = u64::from(seed);
        Layout {
            seed,
            warp_x: Perlin::new(s ^ 0xF15_0001),
            warp_z: Perlin::new(s ^ 0xF15_0002),
            patch: Perlin::new(s ^ 0xF15_0003),
        }
    }

    pub fn seed(&self) -> u32 {
        self.seed
    }

    /// The anchor column of square `(cx, cz)`.
    pub fn anchor(&self, cx: i32, cz: i32) -> (i32, i32) {
        let h = hash2(self.seed ^ 0xF15A_4C40, cx, cz);
        let off = |bits: u32| -JITTER + (unit(bits) * f64::from(2 * JITTER + 1)) as i32;
        (cx * CELL + CELL / 2 + off(h), cz * CELL + CELL / 2 + off(h.rotate_left(16)))
    }

    /// The square whose anchor is nearest to column `(x, z)` after the warp: the id of the ground it would belong to.
    pub fn owner(&self, x: i32, z: i32) -> (i32, i32) {
        let (fx, fz) = (f64::from(x), f64::from(z));
        let wx = fx + WARP * self.warp_x.noise2(fx / WARP_SCALE, fz / WARP_SCALE);
        let wz = fz + WARP * self.warp_z.noise2(fx / WARP_SCALE, fz / WARP_SCALE);
        let (cx, cz) = ((wx as i32).div_euclid(CELL), (wz as i32).div_euclid(CELL));
        let mut best = ((cx, cz), f64::MAX);
        for dz in -1..=1 {
            for dx in -1..=1 {
                let (ax, az) = self.anchor(cx + dx, cz + dz);
                let d = (f64::from(ax) - wx).powi(2) + (f64::from(az) - wz).powi(2);
                if d < best.1 {
                    best = ((cx + dx, cz + dz), d);
                }
            }
        }
        best.0
    }

    /// The patch noise at a column (fish live where it is above [`PATCH_CUT`]).
    pub fn patch(&self, x: i32, z: i32) -> f64 {
        self.patch.fbm2(f64::from(x) / PATCH_SCALE, f64::from(z) / PATCH_SCALE, 3)
    }

    /// Sea depth at a column (0 on land or in a world without a sea).
    pub fn depth(gen: &WorldGen, x: i32, z: i32) -> i32 {
        if gen.layers().water < 3 {
            return 0;
        }
        (SEA_LEVEL - gen.height_at(x, z)).max(0)
    }

    /// Whether fish live at a column of `depth` (its sea depth).
    pub fn in_patch(&self, depth: i32, x: i32, z: i32) -> bool {
        depth >= MIN_DEPTH && self.patch(x, z) > PATCH_CUT
    }

    /// Counts ground `id` on the lattice: every lattice column near its anchor that it owns and fish live in.
    pub fn survey(&self, gen: &WorldGen, id: (i32, i32)) -> Option<Survey> {
        let (ax, az) = self.anchor(id.0, id.1);
        let reach = CELL + 2 * WARP as i32;
        let lo = |a: i32| (a - reach).div_euclid(STRIDE) * STRIDE;
        let mut spots: Vec<(i32, i32, f64)> = Vec::new();
        let mut depth_sum = 0u32;
        for z in (lo(az)..=az + reach).step_by(STRIDE as usize) {
            for x in (lo(ax)..=ax + reach).step_by(STRIDE as usize) {
                let d = Self::depth(gen, x, z);
                if d < MIN_DEPTH || self.owner(x, z) != id {
                    continue;
                }
                let p = self.patch(x, z);
                if p > PATCH_CUT {
                    spots.push((x, z, p));
                    depth_sum += d as u32;
                }
            }
        }
        let samples = spots.len() as u32;
        if samples < MIN_SAMPLES {
            return None;
        }
        let mut hot: Vec<(i32, i32)> = Vec::with_capacity(HOTSPOTS);
        for _ in 0..HOTSPOTS {
            let far =
                |s: &&(i32, i32, f64)| hot.iter().all(|h| (h.0 - s.0).abs().max((h.1 - s.1).abs()) >= HOTSPOT_GAP);
            let best = spots.iter().filter(far).fold(None::<(i32, i32, f64)>, |b, s| match b {
                Some(b) if b.2 >= s.2 => Some(b),
                _ => Some(*s),
            });
            match best {
                Some(b) => hot.push((b.0, b.1)),
                None => break,
            }
        }
        Some(Survey { samples, depth_sum, hot })
    }
}

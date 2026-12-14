//! Starter workers' hut (`HOME-START`): built once beside the opening iron line by `Sim::build_opening`,
//! within 20 blocks of spawn, in sight, and clear of the iron line and starter ore patches.
//!
//! Includes:
//! - 5×5 timber-and-stone shelter with a 45° pitched sloped-plank gable roof (introducing shaped blocks) and a
//!   deliberate 2-cell slope gap over the bunk (patchable for `HOME-REST`).
//! - Usable `BED` (`shape::BED_FOOT_BASE..=55`) inside the hut.
//! - Cold manual `STOVE` pre-set to `COOK_POTATO_ROW` with 4 logs of fuel waiting (burns nothing until fed a potato),
//!   beside an empty `STORAGE` box (ready for early gear or home meal refills within `MEAL_BOX_RADIUS`).
//! - A young cherry tree in front of the hut, bearing from the first day (`food/fruit.rs`).
//! - 2×2 ripe starter potato bed in open sun (4 potatoes per cell on hand harvest, one-time warm head start on
//!   first replanting).

use crate::block::{self, CHERRY_SAPLING, COPPER_ORE, DIRT, GRASS, LOG, PLANKS, STONE_BRICKS, STORAGE, STOVE};
use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::DIRS;
use crate::math::IVec3;
use crate::recipes::COOK_POTATO_ROW;
use crate::shape::{self, Kind};
use crate::sim::{PlayerId, Sim};
use crate::worldgen::{grow_young, kind_of_sapling, WorldGen, SEA_LEVEL};

use super::{Opening, CLEAR, FILL};

/// Key world coordinates of the opening workers' hut (saved since `SAVE_VERSION = 120`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HutSite {
    pub bunk: IVec3,
    pub stove: IVec3,
    pub roof_gap: IVec3,
    /// The foot of the hut's cherry tree (`food/fruit.rs`). Saves 120 and 121 had a berry bush here instead.
    pub tree: IVec3,
    /// Minimum `(x, y, z)` corner of the 2×2 ripe starter potato bed.
    pub garden: IVec3,
}

impl HutSite {
    pub fn write_state(&self, w: &mut ByteWriter) {
        for p in [self.bunk, self.stove, self.roof_gap, self.tree, self.garden] {
            w.ivec3(p);
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<HutSite> {
        Some(HutSite {
            bunk: r.ivec3()?,
            stove: r.ivec3()?,
            roof_gap: r.ivec3()?,
            tree: r.ivec3()?,
            garden: r.ivec3()?,
        })
    }
}

/// The foot of the starter hut's cherry tree, in a world with a hut.
pub fn hut_tree(opening: Option<Opening>) -> Option<IVec3> {
    opening?.hut.map(|h| h.tree)
}

/// Where the cherry tree stands (u, d): at the spawn end of the pad, far enough (more than a young cherry's crown
/// reaches, 5) from the potato bed and the bunk's roof gap that it shades neither, and off the opening's pad.
const TREE_AT: (i32, i32) = (4, 1);
/// The hut's levelled pad from spawn forward (d), with the tree's corner.
const PAD_D: (i32, i32) = (0, 11);

/// Logs waiting in the cold starter stove so the player can cook immediately on adding a potato.
const STARTER_STOVE_FUEL: u32 = 4;

impl Sim {
    /// Builds the workers' hut beside the opening iron pad and returns its key coordinates.
    pub(super) fn build_hut(&mut self, k: usize, ground: i32, coal: Option<IVec3>, iron: Option<IVec3>) -> HutSite {
        let gen = self.world.generator();
        let copper = gen.starter_patch(COPPER_ORE);
        let patches = [coal, iron, copper];
        let (fwd, right) = (DIRS[k], DIRS[(k + 1) % 4]);

        // Pick right (+1, r = 7..=11) or left (-1, r = -12..=-8) side of the iron pad:
        // prefer no starter-patch conflict, dry ground, and lowest roughness relative to spawn ground.
        let side =
            [1i32, -1i32].into_iter().min_by_key(|&s| side_score(gen, fwd, right, ground, s, &patches)).unwrap_or(1);

        // Local hut coordinates: u in 0..=4 moving away from the iron pad, d in 4..=10 moving forward from spawn.
        // u = 0 is the front wall facing the iron line; u = 4 is the back wall.
        let r_of = |u: i32| if side > 0 { 7 + u } else { -8 - u };
        let at = |u: i32, d: i32, y: i32| right * r_of(u) + fwd * d + IVec3::new(0, ground + y, 0);

        // Clear and level the hut pad (u in -1..=5, d in PAD_D) including a 1-block grass walkway to the iron pad.
        for u in -1..=5 {
            for d in PAD_D.0..=PAD_D.1 {
                for y in 1..=CLEAR {
                    self.world.set_block_anywhere(at(u, d, y), block::AIR);
                }
                for y in -FILL..0 {
                    if !block::SOLID[self.world.block_anywhere_or_generate(at(u, d, y)) as usize] {
                        self.world.set_block_anywhere(at(u, d, y), DIRT);
                    }
                }
                let in_hut = (0..=4).contains(&u) && (4..=8).contains(&d);
                self.world.set_block_anywhere(at(u, d, 0), if in_hut { PLANKS } else { GRASS });
            }
        }

        // Walls (y = 1..=2): stone-brick corners, wooden planks walls, open doorway at u = 0, d = 6 (y = 1..=2)
        // facing the iron line, and a window opening at u = 2, d = 4 (y = 2) facing spawn.
        for u in 0..=4 {
            for d in 4..=8 {
                let border = u == 0 || u == 4 || d == 4 || d == 8;
                if !border {
                    continue;
                }
                let corner = (u == 0 || u == 4) && (d == 4 || d == 8);
                for y in 1..=2 {
                    let door = u == 0 && d == 6;
                    let window = u == 2 && d == 4 && y == 2;
                    if door || window {
                        continue;
                    }
                    self.world.set_block_anywhere(at(u, d, y), if corner { STONE_BRICKS } else { PLANKS });
                }
            }
        }

        // Gable end walls (d = 4 and d = 8) closing the triangular peaks above the front/back walls.
        for d in [4, 8] {
            for u in 1..=3 {
                self.world.set_block_anywhere(at(u, d, 3), PLANKS);
            }
            self.world.set_block_anywhere(at(2, d, 4), PLANKS);
        }

        // 45° pitched sloped-plank gable roof along d = 4..=8 (ridge at u = 2, y = 5 half-slab cap; slopes rising
        // inward from u = 0/4 at y = 3 and u = 1/3 at y = 4), with a deliberate 2-cell slope gap over the bunk
        // at (u = 3, d = 6..=7, y = 4) so the player can patch it with planks (and learn shaped blocks).
        let dir_u_pos = if side > 0 { ((k + 1) % 4) as u8 } else { ((k + 3) % 4) as u8 };
        let dir_u_neg = (dir_u_pos + 2) % 4;
        let slope_pos = shape::encode(Kind::Slope { dir: dir_u_pos, inverted: false });
        let slope_neg = shape::encode(Kind::Slope { dir: dir_u_neg, inverted: false });
        for d in 4..=8 {
            self.world.set_shaped_anywhere(at(0, d, 3), PLANKS, slope_pos);
            self.world.set_shaped_anywhere(at(4, d, 3), PLANKS, slope_neg);
            self.world.set_shaped_anywhere(at(1, d, 4), PLANKS, slope_pos);
            if d != 6 && d != 7 {
                self.world.set_shaped_anywhere(at(3, d, 4), PLANKS, slope_neg);
            }
            self.world.set_shaped_anywhere(at(2, d, 5), PLANKS, shape::SLAB_B2);
        }

        // Interior furnishings: usable 2×1×1 bunk spanning `(2,7,1) -> (3,7,1)` under the roof gap, an empty storage
        // box at `(2,5,1)` (within `MEAL_BOX_RADIUS` of the bunk), and a cold camp stove pre-set to Cook Potatoes.
        let bed_dir = dir_u_pos;
        let bunk_foot = at(2, 7, 1);
        let bunk = at(3, 7, 1);
        self.put_bed(PlayerId(0), bunk_foot, bed_dir);
        let roof_gap = at(3, 7, 4);

        let chest = at(2, 5, 1);
        self.put_block(PlayerId(0), chest, STORAGE.into(), k as u8, chest - IVec3::new(0, 1, 0));

        let stove = at(3, 5, 1);
        let stove_dir = dir_u_pos;
        self.put_block(PlayerId(0), stove, STOVE.into(), stove_dir, stove - IVec3::new(0, 1, 0));
        self.factory.set_recipe(stove, Some(COOK_POTATO_ROW));
        self.factory.insert(stove, LOG.into(), STARTER_STOVE_FUEL);

        // Outdoor sunny garden apron (d = 9..=10, open sky): 2×2 ripe starter potatoes. A young cherry tree out front.
        let tree = at(TREE_AT.0, TREE_AT.1, 1);
        self.plant_hut_tree(tree);

        let garden_cells = [at(1, 9, 0), at(2, 9, 0), at(1, 10, 0), at(2, 10, 0)];
        let min_x = garden_cells.iter().map(|c| c.x).min().unwrap_or(0);
        let min_z = garden_cells.iter().map(|c| c.z).min().unwrap_or(0);
        let garden = IVec3::new(min_x, ground, min_z);
        self.farms.place_starter_bed(&mut self.world, garden, 2, 2, self.tick);

        HutSite { bunk, stove, roof_gap, tree, garden }
    }

    /// Grows a young cherry tree standing on `foot`, as a planted sapling would.
    fn plant_hut_tree(&mut self, foot: IVec3) {
        let seed = self.world.generator().seed();
        let mut edits = Vec::new();
        let kind = kind_of_sapling(CHERRY_SAPLING);
        grow_young(kind, foot - IVec3::new(0, 1, 0), seed, seed, |p, id, replace| edits.push((p, id, replace)));
        for (p, id, replace) in edits {
            if replace || self.world.block_anywhere_or_generate(p) == block::AIR {
                self.world.set_block_anywhere(p, id);
            }
        }
    }
}

/// Lower is better: avoids starter ore patches first, then wet low ground, then terrain roughness.
fn side_score(
    gen: &WorldGen,
    fwd: IVec3,
    right: IVec3,
    ground: i32,
    side: i32,
    patches: &[Option<IVec3>],
) -> (u8, i32) {
    let r_of = |u: i32| if side > 0 { 7 + u } else { -8 - u };
    let mut patch_hit = 0u8;
    let mut rough = 0i32;
    for u in -1..=5 {
        for d in PAD_D.0..=PAD_D.1 {
            let c = right * r_of(u) + fwd * d;
            for p in patches.iter().flatten() {
                if (c.x - p.x).abs() <= 5 && (c.z - p.z).abs() <= 5 {
                    patch_hit = 1;
                }
            }
            let h = gen.height_at(c.x, c.z);
            rough += (h - ground).abs();
            if h < SEA_LEVEL {
                rough += 20;
            }
        }
    }
    (patch_hit, rough)
}

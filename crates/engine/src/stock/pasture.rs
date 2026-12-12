//! Per-block pasture grass of a pen (`FARM-STOCK`): each grass block holds its own cover (kg DM/ha), a grazing
//! animal bites the block under its muzzle, and daily regrowth adds to every block. So a herd leaves grazed patches
//! where it fed and moves on to lusher grass (`forage.rs`), and the grass blades thin out block by block
//! (`Stock::grass_height_scale_at`).
//!
//! Invariants: `Pen::cover` has one entry per block of the pen's bounding box (`width × depth`, row-major from
//! `(min_x, min_z)`), 0 where no grass grows; grass never drops below [`MIN_GRAZE_COVER`] by grazing nor rises above
//! [`MAX_COVER_KG_HA`]. `Pen::cover_kg_ha` is the mean over grass blocks, refreshed after every change. Bites round
//! by a hash of tick and block, so totals stay exact without saved remainders.

use super::bouts::{dither, BITE_SHARE_MILLI};
use super::pen::{CellMask, Pen, INITIAL_COVER_KG_HA, MAX_COVER_KG_HA, MAX_PEN_SPAN, MIN_GRAZE_COVER};

/// Cover (thousandths of kg DM/ha) one bite takes from the grazed block: 18 per calibrated bite, times its share.
const GRASS_BITE_MILLI: u32 = 18 * BITE_SHARE_MILLI;

/// Read-only view of a pen's grass, handed to its animals while they step (`PenEnv::grass`).
#[derive(Clone, Copy)]
pub struct Grass<'a> {
    cover: &'a [u16],
    min_x: i32,
    min_z: i32,
    width: i32,
    depth: i32,
}

impl<'a> Grass<'a> {
    pub fn new(cover: &'a [u16], min_x: i32, min_z: i32, width: u8, depth: u8) -> Grass<'a> {
        Grass { cover, min_x, min_z, width: i32::from(width), depth: i32::from(depth) }
    }

    /// Cover (kg DM/ha) on block `(wx, wz)`; 0 outside the pen or where no grass grows.
    pub fn at(&self, wx: i32, wz: i32) -> u16 {
        let (dx, dz) = (wx - self.min_x, wz - self.min_z);
        if dx < 0 || dz < 0 || dx >= self.width || dz >= self.depth {
            return 0;
        }
        self.cover.get((dz * self.width + dx) as usize).copied().unwrap_or(0)
    }

    /// True if block `(wx, wz)` has grass above the grazing floor.
    pub fn edible(&self, wx: i32, wz: i32) -> bool {
        self.at(wx, wz) > MIN_GRAZE_COVER
    }
}

impl Pen {
    /// This pen's grass.
    pub fn grass(&self) -> Grass<'_> {
        Grass::new(&self.cover, self.min_x, self.min_z, self.width, self.depth)
    }

    /// One bite off block `(wx, wz)` at `tick` (nothing if it is at the grazing floor or grows no grass).
    pub(super) fn bite(&mut self, wx: i32, wz: i32, tick: u64) {
        let (dx, dz) = (wx - self.min_x, wz - self.min_z);
        if dx < 0 || dz < 0 || dx >= i32::from(self.width) || dz >= i32::from(self.depth) {
            return;
        }
        let i = (dz * i32::from(self.width) + dx) as usize;
        let Some(c) = self.cover.get_mut(i) else { return };
        if *c > MIN_GRAZE_COVER {
            let roll = tick ^ (u64::from(wx as u32) << 20) ^ (u64::from(wz as u32) << 42);
            *c = c.saturating_sub(dither(GRASS_BITE_MILLI, roll) as u16).max(MIN_GRAZE_COVER);
        }
    }

    /// Adds `kg` of regrowth to every grass block (up to [`MAX_COVER_KG_HA`]).
    pub(super) fn grow_grass(&mut self, kg: u16) {
        for c in self.cover.iter_mut().filter(|c| **c > 0) {
            *c = c.saturating_add(kg).min(MAX_COVER_KG_HA);
        }
        self.refresh_cover_mean();
    }

    /// Recomputes `cover_kg_ha`, the mean over grass blocks (kept as it is while the pen has none).
    pub(super) fn refresh_cover_mean(&mut self) {
        let (sum, n) = self.cover.iter().filter(|c| **c > 0).fold((0u32, 0u32), |(s, n), c| (s + u32::from(*c), n + 1));
        if let Some(mean) = sum.checked_div(n) {
            self.cover_kg_ha = mean as u16;
        }
    }

    /// Rebuilds the grid for a new paddock: blocks that were grass keep their cover, new grass starts at the old mean
    /// (or [`INITIAL_COVER_KG_HA`] on a pen that never had grass).
    pub(super) fn reshape_pasture(&mut self, min_x: i32, min_z: i32, width: u8, depth: u8, grass: &CellMask) {
        let had_grass = self.cover.iter().any(|c| *c > 0);
        let fill = if had_grass { self.cover_kg_ha } else { INITIAL_COVER_KG_HA };
        let old = self.grass();
        let mut cover = vec![0u16; usize::from(width) * usize::from(depth)];
        for dz in 0..i32::from(depth) {
            for dx in 0..i32::from(width) {
                let bit = (dz * MAX_PEN_SPAN + dx) as usize;
                if grass[bit >> 6] & (1u64 << (bit & 63)) == 0 {
                    continue;
                }
                let kept = old.at(min_x + dx, min_z + dz);
                cover[(dz * i32::from(width) + dx) as usize] = if kept > 0 { kept } else { fill };
            }
        }
        self.cover = cover;
        self.refresh_cover_mean();
    }

    /// Spreads one pen-wide cover over every walkable block (saves before per-block grass stored only the mean).
    pub(super) fn spread_cover(&mut self, kg: u16) {
        let (w, d) = (i32::from(self.width), i32::from(self.depth));
        self.cover = vec![0u16; (w * d) as usize];
        for dz in 0..d {
            for dx in 0..w {
                if self.contains_cell(self.min_x + dx, self.min_z + dz) {
                    self.cover[(dz * w + dx) as usize] = kg;
                }
            }
        }
        self.cover_kg_ha = kg;
    }
}

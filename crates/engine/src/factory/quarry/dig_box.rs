//! A quarry's dig box: which cells it digs and in what order (`DigBox`), its size (an odd width from `MIN_WIDTH` to
//! `MAX_WIDTH`, and a depth: how many layers below the quarry's own level, down to bedrock), what counts as ground
//! (`QUARRIABLE`), and `survey` (what is left to dig, for the panel and the placing preview). Geometry only: no state.
//!
//! Invariants: a quarry saves its width and depth as they are (since save 96); older saves stored indices into the
//! old fixed lists, which `legacy` turns into the same box. To change the limits: the constants below.

use crate::block;
use crate::item::ItemId;
use crate::math::{sort_small_by_key, IVec3};
use crate::world::World;
use crate::worldgen::SEA_LEVEL;

use super::super::DIRS;

/// The box's width, odd so it centres on the quarry, and the default size of a new quarry.
pub const MIN_WIDTH: u8 = 3;
pub const MAX_WIDTH: u8 = 15;
pub const DEFAULT_WIDTH: u8 = 7;
/// Layers below the quarry's own level (0 digs only its own level).
pub const DEFAULT_DEPTH: u8 = 16;
/// Before save 96 a quarry's width and depth bytes indexed these (`legacy`).
const LEGACY_WIDTHS: [u8; 4] = [5, 7, 9, 11];
const LEGACY_DEPTHS: usize = 4;

/// What the quarry digs: stone, the rocks, soil and sand. Ore, spent rock (part of a deposit),
/// bedrock, wood, glass, lamps and machines stay.
pub const QUARRIABLE: [bool; block::TABLE_LEN] = {
    let mut t = [false; block::TABLE_LEN];
    let ids = [
        block::STONE,
        block::DIRT,
        block::GRASS,
        block::SAND,
        block::GRANITE,
        block::SANDSTONE,
        block::BASALT,
        block::RUSTY_SOIL,
        block::DARK_SOIL,
        block::GREEN_SOIL,
        block::PALE_SOIL,
        block::RUSTY_SAND,
        block::DARK_SAND,
        block::GREEN_SAND,
        block::PALE_SAND,
    ];
    let mut i = 0;
    while i < ids.len() {
        t[ids[i] as usize] = true;
        i += 1;
    }
    t
};

/// Whether `w` is a width a quarry can take.
pub fn valid_width(w: u8) -> bool {
    (MIN_WIDTH..=MAX_WIDTH).contains(&w) && w % 2 == 1
}

/// The deepest a quarry standing at height `top` digs: down to the layer just above the bedrock floor at y 0.
pub fn max_depth(top: i32) -> u8 {
    (top - 1).clamp(0, i32::from(u8::MAX)) as u8
}

/// The depth whose bottom layer is `floor` for a quarry at height `top`, within what it can dig.
pub fn depth_to(top: i32, floor: i32) -> u8 {
    (top - floor).clamp(0, i32::from(max_depth(top))) as u8
}

/// A save older than 96's width and depth indices for a quarry at height `top`, as the width and depth of the same
/// box, and whether that box was empty (it stood below its "to sea level" floor). `None` for indices out of range.
pub fn legacy(top: i32, width: u8, depth: u8) -> Option<(u8, u8, bool)> {
    let width = *LEGACY_WIDTHS.get(width as usize)?;
    if depth as usize >= LEGACY_DEPTHS {
        return None;
    }
    let floor = match depth {
        0 => top - 8,
        1 => top - 16,
        2 => SEA_LEVEL + 1,
        _ => 1,
    };
    Some((width, depth_to(top, floor.max(1)), floor > top))
}

/// The cells a quarry digs, in order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DigBox {
    pub pos: IVec3,
    pub facing: u8,
    pub width: i32,
    /// The highest and lowest layer.
    pub top: i32,
    pub bottom: i32,
}

impl DigBox {
    /// The box of a quarry at `pos` facing `facing` (a `DIRS` index), `width` wide and `depth` layers below its level
    /// (never below y 1).
    pub fn new(pos: IVec3, facing: u8, width: u8, depth: u8) -> DigBox {
        let bottom = (pos.y - i32::from(depth)).max(1).min(pos.y);
        DigBox { pos, facing: facing % 4, width: i32::from(width.max(1)), top: pos.y, bottom }
    }

    pub fn layers(&self) -> u32 {
        (self.top - self.bottom + 1).max(0) as u32
    }

    pub fn cells(&self) -> u32 {
        self.layers() * (self.width * self.width) as u32
    }

    /// Cell `i`: layer by layer from the top; in a layer, row by row away from the quarry, back and forth.
    pub fn cell(&self, i: u32) -> IVec3 {
        let w = self.width as u32;
        let (layer, k) = (i / (w * w), i % (w * w));
        let (row, c) = (k / w, k % w);
        let col = if row % 2 == 1 { w - 1 - c } else { c };
        let (ahead, side) = (row as i32 + 1, col as i32 - self.width / 2);
        let at = self.column(ahead, side);
        IVec3::new(at.x, self.top - layer as i32, at.z)
    }

    /// The column `ahead` cells in front of the quarry and `side` to its right, at the quarry's height.
    pub fn column(&self, ahead: i32, side: i32) -> IVec3 {
        let (d, r) = (DIRS[self.facing as usize], DIRS[(self.facing as usize + 1) % 4]);
        IVec3::new(self.pos.x + d.x * ahead + r.x * side, self.top, self.pos.z + d.z * ahead + r.z * side)
    }

    /// The lowest and highest corner cells.
    pub fn bounds(&self) -> (IVec3, IVec3) {
        let w = self.width * self.width;
        let (a, b) = (self.cell(0), self.cell((w - 1) as u32));
        let lo = IVec3::new(a.x.min(b.x), self.bottom, a.z.min(b.z));
        (lo, IVec3::new(a.x.max(b.x), self.top, a.z.max(b.z)))
    }
}

/// What is left to dig from cell `from` on, among the loaded cells of `world` (a query):
/// how many blocks and the two commonest drops.
#[inline(never)]
pub fn survey(dig: &DigBox, from: u32, world: &World) -> (u32, Vec<ItemId>) {
    let mut counts: Vec<(ItemId, u32)> = Vec::new();
    for i in from..dig.cells() {
        let Some(b) = world.get_block(dig.cell(i)).filter(|&b| QUARRIABLE[b as usize]) else { continue };
        let drop = ItemId::block(block::def(b).drop);
        match counts.iter_mut().find(|c| c.0 == drop) {
            Some(c) => c.1 += 1,
            None => counts.push((drop, 1)),
        }
    }
    let total = counts.iter().map(|c| c.1).sum();
    sort_small_by_key(&mut counts, |c| u32::MAX - c.1);
    (total, counts.iter().take(2).map(|c| c.0).collect())
}

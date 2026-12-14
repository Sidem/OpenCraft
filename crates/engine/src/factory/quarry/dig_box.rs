//! A quarry's dig box: which cells it digs and in what order (`DigBox`), its excavation mode (`QuarryMode`: straight
//! `Shaft`, concentric `Terraced` open-pit benches, walkable spiral `Ramp`, or upward `Hillside` bench cut), its size
//! (odd width `MIN_WIDTH..=MAX_WIDTH`, depth/cut height), what counts as ground (`QUARRIABLE`), and `survey`.
//! Geometry only: no state.
//!
//! Invariants: a quarry saves its width and depth as they are (since save 96) and its mode since save 125; older saves
//! stored indices into fixed lists (`legacy`) and default to `QuarryMode::Shaft`.

use crate::block;
use crate::item::ItemId;
use crate::math::{sort_small_by_key, IVec3};
use crate::world::World;
use crate::worldgen::{SEA_LEVEL, WORLD_HEIGHT};

use super::super::DIRS;

/// The box's width, odd so it centres on the quarry, and the default size of a new quarry.
pub const MIN_WIDTH: u8 = 3;
pub const MAX_WIDTH: u8 = 15;
pub const DEFAULT_WIDTH: u8 = 7;
/// Layers below the quarry's own level (0 digs only its own level).
pub const DEFAULT_DEPTH: u8 = 16;
/// Vertical height (blocks) per bench in terraced open-pit mode.
pub const TERRACE_STEP: u32 = 2;
/// Vertical height (blocks) per highwall bench in hillside cut mode.
pub const HILLSIDE_STEP: u32 = 3;
/// Before save 96 a quarry's width and depth bytes indexed these (`legacy`).
const LEGACY_WIDTHS: [u8; 4] = [5, 7, 9, 11];
const LEGACY_DEPTHS: usize = 4;

/// Excavation profile of a quarry, modelled on real-world surface mining methods.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum QuarryMode {
    /// Classic vertical square shaft straight down from the quarry's level.
    #[default]
    Shaft = 0,
    /// Open-pit terraced benches: steps inward 1 block on every side every 2 layers (min 3×3 floor).
    Terraced = 1,
    /// Open-pit quarry with a continuous walkable spiral haul road descending around the pit walls.
    Ramp = 2,
    /// Hillside bench cut: strips overburden top-down from hills above the quarry down to a flat floor at `pos.y`,
    /// carving stepped highwall benches into the far face.
    Hillside = 3,
}

impl QuarryMode {
    pub const ALL: [QuarryMode; 4] = [QuarryMode::Shaft, QuarryMode::Terraced, QuarryMode::Ramp, QuarryMode::Hillside];

    pub fn from_u8(v: u8) -> Option<QuarryMode> {
        Self::ALL.get(v as usize).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            QuarryMode::Shaft => "Shaft",
            QuarryMode::Terraced => "Terraced",
            QuarryMode::Ramp => "Haul ramp",
            QuarryMode::Hillside => "Hillside",
        }
    }
}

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

/// The deepest a downward quarry standing at height `top` digs: down to the layer just above bedrock (y 1).
pub fn max_depth(top: i32) -> u8 {
    (top - 1).clamp(0, i32::from(u8::MAX)) as u8
}

/// Maximum depth (or upward cut height for `Hillside`) for a quarry standing at `y`.
pub fn max_depth_for(y: i32, mode: QuarryMode) -> u8 {
    match mode {
        QuarryMode::Hillside => (WORLD_HEIGHT - 1 - y).clamp(0, i32::from(u8::MAX)) as u8,
        QuarryMode::Shaft | QuarryMode::Terraced | QuarryMode::Ramp => max_depth(y),
    }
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
    pub mode: QuarryMode,
}

impl DigBox {
    /// The dig volume of a quarry at `pos` facing `facing` (`DIRS` index), `width` wide, `depth` layers below (or
    /// above for `Hillside`), clamped between y 1 and `WORLD_HEIGHT - 1`.
    pub fn new(pos: IVec3, facing: u8, width: u8, depth: u8, mode: QuarryMode) -> DigBox {
        let (top, bottom) = match mode {
            QuarryMode::Hillside => {
                let top = (pos.y + i32::from(depth)).min(WORLD_HEIGHT - 1).max(pos.y);
                (top, pos.y)
            }
            QuarryMode::Shaft | QuarryMode::Terraced | QuarryMode::Ramp => {
                let bottom = (pos.y - i32::from(depth)).max(1).min(pos.y);
                (pos.y, bottom)
            }
        };
        DigBox { pos, facing: facing % 4, width: i32::from(width.max(1)), top, bottom, mode }
    }

    pub fn layers(&self) -> u32 {
        (self.top - self.bottom + 1).max(0) as u32
    }

    pub fn cells(&self) -> u32 {
        self.layers() * (self.width * self.width) as u32
    }

    /// `(layer, row, col)` for flat index `i` (top-down, serpentine back and forth each layer).
    fn coords(&self, i: u32) -> (u32, i32, i32) {
        let w = self.width as u32;
        let (layer, k) = (i / (w * w), i % (w * w));
        let (row, c) = (k / w, k % w);
        let col = if row % 2 == 1 { w - 1 - c } else { c };
        (layer, row as i32, col as i32)
    }

    /// Cell `i`: layer by layer from the top; in a layer, row by row away from the quarry, back and forth.
    pub fn cell(&self, i: u32) -> IVec3 {
        let (layer, row, col) = self.coords(i);
        let (ahead, side) = (row + 1, col - self.width / 2);
        let at = self.column(ahead, side);
        IVec3::new(at.x, self.top - layer as i32, at.z)
    }

    /// Whether cell `i` is excavated under `self.mode` (false for preserved benches, haul roads, or highwalls).
    pub fn includes(&self, i: u32) -> bool {
        if i >= self.cells() {
            return false;
        }
        let (layer, row, col) = self.coords(i);
        self.digs(layer, row, col)
    }

    /// Whether `(layer, row, col)` (`row` 0..width ahead, `col` 0..width left-to-right, `layer` 0 at `top`) is dug.
    pub fn digs(&self, layer: u32, row: i32, col: i32) -> bool {
        let w = self.width;
        match self.mode {
            QuarryMode::Shaft => true,
            QuarryMode::Terraced => {
                let inset = ((layer / TERRACE_STEP) as i32).min((w - 3).max(0) / 2);
                row >= inset && row < w - inset && col >= inset && col < w - inset
            }
            QuarryMode::Ramp => {
                let max_d = self.layers().saturating_sub(1);
                let Some(road) = self.ramp_depth(row, col) else { return true };
                road >= max_d || layer < road
            }
            QuarryMode::Hillside => {
                let highwall = ((layer / HILLSIDE_STEP) as i32).min((w - 3).max(0));
                row < w - highwall
            }
        }
    }

    /// For `Ramp` mode: depth (layers below `top`) of the spiral haul road surface at `(row, col)`, or `None` at the
    /// exact dead-centre column of an odd grid. Drops 1 block every 2 horizontal blocks clockwise from `(0, 0)`,
    /// stepping inward one ring per full loop for deep pits.
    pub fn ramp_depth(&self, row: i32, col: i32) -> Option<u32> {
        let w = self.width;
        let ring = row.min(col).min(w - 1 - row).min(w - 1 - col);
        let ring_w = w - 2 * ring;
        if ring_w <= 1 {
            return None;
        }
        let (r0, c0, m) = (row - ring, col - ring, ring_w - 1);
        let s = if r0 == 0 {
            c0
        } else if c0 == m {
            m + r0
        } else if r0 == m {
            2 * m + (m - c0)
        } else {
            3 * m + (m - r0)
        };
        let outer_drop = 2 * ring * (w - ring);
        Some((outer_drop + s / 2) as u32)
    }

    /// The column `ahead` cells in front of the quarry and `side` to its right, at `self.top`.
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
        if !dig.includes(i) {
            continue;
        }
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

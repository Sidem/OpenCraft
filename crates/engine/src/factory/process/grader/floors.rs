//! Ordered multi-layer flooring stack for the Site Grader (`factory/process/grader/`): up to `MAX_FLOOR_LAYERS`
//! vertical strata ordered top-to-bottom from `grade_y` downward, with cumulative thickness at most `MAX_FLOOR_DEPTH`.
//!
//! Invariants: an empty stack (`len == 0`) means Natural (keep existing ground intact, only filling hollows/water);
//! every active entry has `block != AIR`, `depth >= 1`, and a valid paving block; the sum of active depths never
//! exceeds `MAX_FLOOR_DEPTH`. Unused trailing slots are zeroed so `PartialEq` and `Copy` are canonical.
//! To extend: add curated blocks to `FLOOR_CHOICES` or raise `MAX_FLOOR_DEPTH` (keep within `MAX_FILL_DEPTH`).

use crate::block::{self, BlockId, AIR, CLAY_BRICKS, CONCRETE, DIRT, PLANKS, SAND, SLAG, STONE, STONE_BRICKS};
use crate::bytes::{ByteReader, ByteWriter};
use crate::item::ItemId;

use super::work::is_paving_block;

/// Maximum distinct vertical strata in a Site Grader's floor profile (matches its 4 input buffer slots).
pub const MAX_FLOOR_LAYERS: usize = 4;
/// Maximum total flooring depth below and including `grade_y` (matches `MAX_FILL_DEPTH`).
pub const MAX_FLOOR_DEPTH: u8 = 10;
/// Curated floor materials offered in the Site Grader panel (`AIR` = keep natural ground).
pub const FLOOR_CHOICES: &[BlockId] = &[AIR, CONCRETE, STONE_BRICKS, CLAY_BRICKS, PLANKS, DIRT, STONE, SAND, SLAG];

/// One stratum in a Site Grader's floor profile: `depth` consecutive blocks of `block`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct FloorLayer {
    pub block: BlockId,
    pub depth: u8,
}

/// Top-to-bottom stack of flooring strata starting at `grade_y` (`depth 0` = surface).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct FloorStack {
    pub layers: [FloorLayer; MAX_FLOOR_LAYERS],
    pub len: u8,
}

impl FloorStack {
    /// Keep existing natural ground intact (only cut hills and fill hollows).
    pub const NATURAL: FloorStack =
        FloorStack { layers: [FloorLayer { block: AIR, depth: 0 }; MAX_FLOOR_LAYERS], len: 0 };

    /// One-layer floor of `block` with thickness `depth` (`AIR` or `0` gives `NATURAL`).
    pub fn single(block: BlockId, depth: u8) -> FloorStack {
        if block == AIR || depth == 0 {
            return Self::NATURAL;
        }
        Self::from_pairs(&[(block, depth)])
    }

    /// Normalises `(block, depth)` pairs: skips `AIR`, `0` depth and non-paving blocks, caps count and total depth.
    pub fn from_pairs(pairs: &[(BlockId, u8)]) -> FloorStack {
        let mut out = Self::NATURAL;
        let mut used = 0u8;
        for &(block, depth) in pairs {
            if out.len as usize >= MAX_FLOOR_LAYERS || used >= MAX_FLOOR_DEPTH {
                break;
            }
            if block == AIR || depth == 0 || !is_paving_block(ItemId::block(block)) {
                continue;
            }
            let take = depth.min(MAX_FLOOR_DEPTH - used);
            out.layers[out.len as usize] = FloorLayer { block, depth: take };
            out.len += 1;
            used += take;
        }
        out
    }

    /// Active strata from top (`grade_y`) to bottom.
    pub fn slice(&self) -> &[FloorLayer] {
        &self.layers[..usize::from(self.len).min(MAX_FLOOR_LAYERS)]
    }

    /// Whether every entry is a valid paving block and total depth is within bounds (empty is valid = Natural).
    pub fn is_valid(&self) -> bool {
        if usize::from(self.len) > MAX_FLOOR_LAYERS {
            return false;
        }
        let mut total = 0u16;
        for l in self.slice() {
            if l.block == AIR || l.depth == 0 || !is_paving_block(ItemId::block(l.block)) {
                return false;
            }
            total += u16::from(l.depth);
        }
        total <= u16::from(MAX_FLOOR_DEPTH)
    }

    /// Canonical copy with unused trailing slots zeroed and total depth clamped.
    pub fn normalized(&self) -> FloorStack {
        let mut pairs = [(AIR, 0u8); MAX_FLOOR_LAYERS];
        let n = self.slice().len();
        for (dst, src) in pairs.iter_mut().zip(self.slice()) {
            *dst = (src.block, src.depth);
        }
        Self::from_pairs(&pairs[..n])
    }

    /// True when no floor replacement is configured (keep existing ground as-is).
    pub fn is_natural(&self) -> bool {
        self.len == 0
    }

    /// True when representable by the legacy single-block `Setup::Grader` tag alone (Natural or 1 layer of depth 1).
    pub fn is_legacy_unit(&self) -> bool {
        self.len == 0 || (self.len == 1 && self.layers[0].depth == 1)
    }

    /// Total blocks tiled downward from `grade_y` (`0..=MAX_FLOOR_DEPTH`).
    pub fn total_depth(&self) -> u8 {
        self.slice().iter().fold(0u8, |acc, l| acc.saturating_add(l.depth))
    }

    /// Surface block at `grade_y` (`AIR` when Natural).
    pub fn top_block(&self) -> BlockId {
        if self.len > 0 {
            self.layers[0].block
        } else {
            AIR
        }
    }

    /// Desired block at `depth_below_grade` blocks below `grade_y` (`0` = `grade_y`, `1` = `grade_y - 1`, …).
    pub fn block_at_depth(&self, depth_below_grade: u8) -> BlockId {
        let mut rem = depth_below_grade;
        for l in self.slice() {
            if rem < l.depth {
                return l.block;
            }
            rem -= l.depth;
        }
        AIR
    }

    /// Whether `block` appears in any active stratum.
    pub fn uses(&self, block: BlockId) -> bool {
        block != AIR && self.slice().iter().any(|l| l.block == block)
    }

    /// Number of distinct block materials required across all active strata (`0..=MAX_FLOOR_LAYERS`).
    pub fn distinct_blocks(&self) -> u8 {
        let mut seen = [AIR; MAX_FLOOR_LAYERS];
        let mut count = 0usize;
        for l in self.slice() {
            if !seen[..count].contains(&l.block) {
                seen[count] = l.block;
                count += 1;
            }
        }
        count as u8
    }

    /// Compact player-facing summary for status lines (e.g. `"Natural"`, `"Concrete"`, `"Stone ×1 + Dirt ×5"`).
    pub fn summary(&self) -> String {
        let s = self.slice();
        if s.is_empty() {
            return "Natural".to_string();
        }
        if s.len() == 1 && s[0].depth == 1 {
            return block::def(s[0].block).name.to_string();
        }
        s.iter().map(|l| format!("{} ×{}", block::def(l.block).name, l.depth)).collect::<Vec<_>>().join(" + ")
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        let s = self.slice();
        w.u8(s.len() as u8);
        for l in s {
            w.block(l.block);
            w.u8(l.depth);
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<FloorStack> {
        let len = usize::from(r.u8()?);
        if len > MAX_FLOOR_LAYERS {
            return None;
        }
        let mut out = Self::NATURAL;
        let mut total = 0u16;
        for slot in out.layers.iter_mut().take(len) {
            let block = r.block()?;
            let depth = r.u8()?;
            if block == AIR || depth == 0 {
                return None;
            }
            total += u16::from(depth);
            *slot = FloorLayer { block, depth };
        }
        if total > u16::from(MAX_FLOOR_DEPTH) {
            return None;
        }
        out.len = len as u8;
        Some(out)
    }
}

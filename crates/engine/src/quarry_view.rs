//! The quarry console's bird's-eye view (presentation only, `web/src/ui/quarry-view.ts`): the ground round a quarry
//! seen from above, turned so the quarry faces up the picture, wide and long enough for its largest box. The host
//! draws the box's square over it at the width being chosen.
//!
//! Invariants: a query on loaded chunks (`World::get_block`; unloaded columns are transparent); never touches the core.
//! A cell is its column's top block in its map colour (leaves left out, so the ground under trees shows), darker the
//! lower it lies than the quarry's level, so the pit shows as it deepens. To show more round the box: `MARGIN`.

use crate::block::{is_leaves, AIR};
use crate::factory::{DigBox, QuarryMode, MAX_WIDTH};
use crate::math::IVec3;
use crate::Game;

/// Columns shown round the largest box, on each side and behind the quarry.
pub const MARGIN: i32 = 3;
/// Header bytes before the cells: `[columns, rows, MARGIN]`.
pub const VIEW_HEADER: usize = 3;
/// Layers above the quarry's level the top-block search starts at.
const SCAN_UP: i32 = 24;
/// Brightness change per layer above or below the quarry's level, in 1/256ths, and the layers that saturate it.
const SHADE_PER_LAYER: i32 = 6;
const SHADE_DOWN: i32 = 32;
const SHADE_UP: i32 = 8;

impl Game {
    /// The view round the quarry at `pos`: `[columns, rows, MARGIN]`, then `rows × columns` cells of `[r, g, b, a]`
    /// (a 0: not loaded), top row first. The top row lies farthest ahead; the quarry is the middle column of the row
    /// `MARGIN` from the bottom, and its box starts on the row above. Empty if there is no quarry there.
    pub(crate) fn quarry_view_at(&self, pos: IVec3) -> Vec<u8> {
        let Some(q) = self.sim.factory.quarry(pos) else { return Vec::new() };
        let frame = DigBox::new(pos, q.dig_box().facing, MAX_WIDTH, 0, QuarryMode::Shaft);
        let half = i32::from(MAX_WIDTH) / 2 + MARGIN;
        let (cols, rows) = (2 * half + 1, i32::from(MAX_WIDTH) + 2 * MARGIN + 1);
        let mut out = Vec::with_capacity(VIEW_HEADER + (cols * rows * 4) as usize);
        out.extend_from_slice(&[cols as u8, rows as u8, MARGIN as u8]);
        for row in 0..rows {
            let ahead = i32::from(MAX_WIDTH) + MARGIN - row;
            for side in -half..=half {
                let at = frame.column(ahead, side);
                out.extend_from_slice(&self.top_cell(at.x, at.z, pos.y));
            }
        }
        out
    }

    /// Column `(x, z)`'s top block colour, shaded by its height against `level`; transparent if not loaded.
    fn top_cell(&self, x: i32, z: i32, level: i32) -> [u8; 4] {
        for y in (0..=level + SCAN_UP).rev() {
            let Some(b) = self.sim.world.get_block(IVec3::new(x, y, z)) else { return [0; 4] };
            if b == AIR || is_leaves(b) {
                continue;
            }
            let k = 256 + (y - level + 1).clamp(-SHADE_DOWN, SHADE_UP) * SHADE_PER_LAYER;
            let [r, g, b] = self.minimap.block_color(b).map(|c| ((i32::from(c) * k) >> 8).min(255) as u8);
            return [r, g, b, 255];
        }
        [0; 4]
    }
}

#[cfg(test)]
mod tests;

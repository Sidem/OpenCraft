//! X-ray goggles' view: what the player built, drawn through the ground. Presentation only: wearing the goggles is core
//! state (`Inventory::has_xray_goggles`, the Head slot), but whether the view is switched on is a local setting the host
//! sends (`set_xray_enabled`), never saved and never in the state hash.
//!
//! Each frame, while the view is active, the factory's box records (the span `frame.rs` wrote between the avatars and the
//! wires, so dropped items, players and previews are never in it) within [`RADIUS`] of the camera are copied into
//! `Xray::boxes` and its round bodies into `Xray::round`, capped at [`MAX_RECORDS`]. The host draws them after the
//! terrain and before the solid boxes, with the depth test set to *greater*, so only what the terrain hides shows
//! (`web/src/render/boxes.ts` `drawXray`). Nothing here touches chunks or meshes, and with the goggles off no work is
//! done. The view is off in the strategy view, whose record list is compacted (`strategy.rs`).
//! To change the look: the radius and fade start here, the tint and flat shading in `render/boxes.ts` and `shaders.ts`.

use std::ops::Range;

use crate::box_pack::PACKED_WORDS;
use crate::math::Vec3;
use crate::view_cone::ViewCone;
use crate::Game;

/// Blocks around the camera within which buried machines show.
pub const RADIUS: f32 = 28.0;
/// The share of [`RADIUS`] where the view starts to fade out, so the edge is soft, not a wall.
pub const FADE_FROM: f32 = 0.6;
/// The most records one frame copies (a packed record is 32 bytes): a dense base near the camera must not cost a frame.
const MAX_RECORDS: usize = 24_000;

pub(crate) struct Xray {
    /// The player's choice (default on, so goggles just put on work at once).
    pub enabled: bool,
    /// Whether the last frame hit [`MAX_RECORDS`] (a test and the bench read it).
    pub capped: bool,
}

impl Default for Xray {
    fn default() -> Self {
        Xray { enabled: true, capped: false }
    }
}

impl Game {
    /// Fills `packed.xray` and `packed.xray_round` directly from the already-packed dynamic factory spans plus cached
    /// packed static chunks near `eye` and inside `cone`, or empties them when inactive.
    pub(crate) fn write_xray(
        &mut self,
        (box_span, round_span): (Range<usize>, Range<usize>),
        eye: Vec3,
        cone: &ViewCone,
    ) {
        self.packed.xray.clear();
        self.packed.xray_round.clear();
        if !self.xray_active() {
            self.xray.capped = false;
            return;
        }
        let r2 = RADIUS * RADIUS;
        let mut total = 0usize;
        let mut capped = false;
        for (src, dst) in [
            (&self.packed.boxes[box_span], &mut self.packed.xray),
            (&self.packed.round[round_span], &mut self.packed.xray_round),
        ] {
            for rec in src.chunks_exact(PACKED_WORDS) {
                let (rx, ry, rz) = (f32::from_bits(rec[0]), f32::from_bits(rec[1]), f32::from_bits(rec[2]));
                if rx * rx + ry * ry + rz * rz > r2 {
                    continue;
                }
                if total >= MAX_RECORDS {
                    capped = true;
                    break;
                }
                dst.extend_from_slice(rec);
                total += 1;
            }
            if capped {
                break;
            }
        }
        if !capped {
            capped = self.static_boxes.copy_xray_packed(
                eye,
                cone,
                RADIUS,
                MAX_RECORDS,
                &mut self.packed.xray,
                &mut self.packed.xray_round,
            );
        }
        self.xray.capped = capped;
    }
}

#[cfg(test)]
mod tests;

//! Resizing a box before it is copied (the local player's hands, presentation only): Z held down at the second corner
//! keeps the box where it is instead of copying at once. The side the player looks toward is lit; the wheel pushes it
//! out (forward) or pulls it in (back), and letting go of Z copies the box. This is how a box takes what no aim reaches:
//! cells in the air, under the ground, behind a wall. A tap of Z copies on letting go too, so tapping is unchanged.
//!
//! Invariant: the box stays at least one cell and at most [`MAX_SPAN`] along every axis.

use super::hands::SELECT_GOLD;
use super::MAX_SPAN;
use crate::math::{IVec3, Vec3};
use crate::{sound, Game};

/// The lit side's colour (`web/src/render/outlines.ts`: filled too).
const LIT: i32 = 0xffffff | 0x100_0000;

impl Game {
    /// The second Z went down: the box between the corners stays as it is until Z is let go (`hold_box`).
    pub(super) fn hold_corners(&mut self, lo: IVec3, hi: IVec3) {
        self.library.selection = Some((lo, hi));
        self.library.sizing = true;
    }

    /// Whether Z is down, told each frame: let go after the second corner, it copies the box.
    pub(crate) fn hold_box(&mut self, on: bool) {
        if !self.library.sizing || on && self.ghost_mode {
            return;
        }
        self.library.sizing = false;
        if let Some((lo, hi)) = self.library.selection.take().filter(|_| self.ghost_mode) {
            self.copy_box(lo, hi);
        }
    }

    /// The wheel while Z holds a box: forward pushes the lit side out a cell, back pulls it in. False when no box is
    /// held, so the wheel picks a slot as ever.
    pub(crate) fn resize_box(&mut self, delta: i32) -> bool {
        let Some((lo, hi)) = self.library.selection.filter(|_| self.library.sizing && delta != 0) else { return false };
        let side = self.lit_side();
        let step = if delta < 0 { side } else { IVec3::ZERO - side };
        let (lo, hi) = if side.x + side.y + side.z > 0 { (lo, hi + step) } else { (lo + step, hi) };
        let size = hi - lo + IVec3::new(1, 1, 1);
        let fits = size.x.min(size.y).min(size.z) >= 1 && size.x.max(size.y).max(size.z) <= MAX_SPAN;
        if fits {
            self.library.selection = Some((lo, hi));
        }
        let (kind, volume) = if fits { (sound::PICKUP, 0.25) } else { (sound::DENIED, 0.6) };
        self.sounds.push(kind, 0, Vec3::new(0.0, -0.4, 0.0), volume);
        true
    }

    /// The selected box's outline (7 numbers), and while Z holds it, its lit side: the layer of cells on that side.
    pub(super) fn selected_boxes(&self, (lo, hi): (IVec3, IVec3)) -> Vec<i32> {
        let mut out = vec![lo.x, lo.y, lo.z, hi.x, hi.y, hi.z, SELECT_GOLD];
        if self.library.sizing {
            let n = self.lit_side();
            let pick = |l: i32, h: i32, n: i32| match n {
                1 => (h, h),
                -1 => (l, l),
                _ => (l, h),
            };
            let ((x0, x1), (y0, y1), (z0, z1)) = (pick(lo.x, hi.x, n.x), pick(lo.y, hi.y, n.y), pick(lo.z, hi.z, n.z));
            out.extend([x0, y0, z0, x1, y1, z1, LIT]);
        }
        out
    }

    /// The side of a box the player looks toward, as its outward normal: the top or bottom when the look is steeper than
    /// 45 degrees, else the nearest of the four ways.
    fn lit_side(&self) -> IVec3 {
        let d = self.body().look_dir();
        let way = |v: f64| if v < 0.0 { -1 } else { 1 };
        let (x, y, z) = (d.x.abs(), d.y.abs(), d.z.abs());
        if y >= x && y >= z {
            IVec3::new(0, way(d.y), 0)
        } else if x >= z {
            IVec3::new(way(d.x), 0, 0)
        } else {
            IVec3::new(0, 0, way(d.z))
        }
    }
}

#[cfg(test)]
mod tests;

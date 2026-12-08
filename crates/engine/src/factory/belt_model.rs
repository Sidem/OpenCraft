//! Drawing a belt (presentation only): its frame (a scrolling top between two rails, the Mk studs, or its shape's or
//! corner's model: `belt_shape.rs`, `belt_curve.rs`) and where each riding item's box sits. `Belt::model`
//! (`belt.rs`) draws the frame and the items; the crosshair uses `frame` and `item_box`.

use std::f32::consts::FRAC_PI_2;

use crate::block::tex;
use crate::entities::push_item_model;
use crate::item;
use crate::math::Vec3;

use super::belt::{ride_unit, Belt, BeltItem, BELT_HEIGHT, BELT_TIERS, ITEM_DETAIL_RANGE};
use super::belt_shape::Shape;
use super::links::{Link, Slot};
use super::render::{mark_belt_scroll, push_box};
use super::tier_mark;

impl Belt {
    /// It hands items onto the start of another belt (not into one's side).
    pub(super) fn hands_to_belt(&self) -> bool {
        matches!(self.out, Link::Belt { mid: false, .. })
    }

    /// It runs into a machine's port or a router's opening, where the items vanish (no end bar).
    pub(super) fn ends_in_opening(&self) -> bool {
        matches!(self.out, Link::Machine(Slot::Process(_) | Slot::Router(_)))
    }

    /// Where a riding item's box centre is and how big it is, `base` being the cell's bottom centre.
    pub(super) fn item_pose(&self, it: &BeltItem, base: Vec3) -> Option<(Vec3, [f32; 3])> {
        let def = item::def(it.item)?;
        let (x, y, z) = self.item_at(it.p);
        let size = def.size.map(|s| s * ride_unit(it.item));
        Some((base + Vec3::new(x as f64, (y + BELT_HEIGHT + size[1] * 0.5) as f64, z as f64), size))
    }

    /// A plain box for item `it`, for the crosshair (`belt_items.rs`), unless it is out of sight; the cell's centre
    /// is `rel`. Returns whether a box was pushed.
    pub(super) fn item_box(&self, it: &BeltItem, out: &mut Vec<f32>, rel: Vec3) -> bool {
        let pose = self.item_pose(it, rel - Vec3::new(0.0, 0.5, 0.0)).filter(|_| self.shows(it.p));
        if let Some((pos, size)) = pose {
            push_box(out, pos, self.dir as f32 * FRAC_PI_2, size, 0.0, [0; 3], false);
        }
        pose.is_some()
    }

    /// The belt without its items (also what the crosshair hits, `hitbox.rs`).
    pub(super) fn frame(&self, out: &mut Vec<f32>, rel: Vec3, _time: f64) {
        self.frame_static(out, rel);
        self.write_studs(out, rel);
    }

    /// Static geometry of the belt frame (camera- and time-independent: belt tops carry the shader's scroll tag).
    pub(super) fn frame_static(&self, out: &mut Vec<f32>, rel: Vec3) {
        const DIR_SC: [(f32, f32); 4] = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)];
        let base = rel - Vec3::new(0.0, 0.5, 0.0);
        let yaw = self.dir as f32 * FRAC_PI_2;
        let (s, c) = DIR_SC[self.dir as usize & 3];
        let at = |x: f32, y: f32, z: f32| base + Vec3::new((c * x - s * z) as f64, y as f64, (s * x + c * z) as f64);
        if let (Shape::Flat, Some(side)) = (self.shape, self.curve_from) {
            return self.curve_model(out, base, side);
        }
        if matches!(self.shape, Shape::Flat | Shape::Entry | Shape::Exit | Shape::Power) {
            let top = [BELT_TIERS[self.tier as usize].top, tex::FRAME, tex::FRAME];
            push_box(out, at(0.0, BELT_HEIGHT * 0.5, 0.0), yaw, [0.84, BELT_HEIGHT, 1.0], 0.0, top, true);
            mark_belt_scroll(out, self.tier);
            for side in [-0.46, 0.46] {
                let rail = [tex::FRAME, tex::belt_rail(self.tier), tex::FRAME];
                push_box(out, at(side, 0.13, 0.0), yaw, [0.08, 0.26, 1.0], 0.0, rail, true);
            }
            // Cross bars only where the belt ends: none between two belts that hand items on, so a run reads as one, and
            // none at a machine's or router's opening, so the belt runs straight in or out.
            let (front, back) = (self.hands_to_belt() || self.ends_in_opening(), self.fed_by_belt || self.fed_by_port);
            for (z, joined) in [(-0.45, front), (0.45, back)] {
                if !joined {
                    push_box(out, at(0.0, 0.2, z), yaw, [0.83, 0.07, 0.08], 0.0, [tex::DRILL; 3], false);
                }
            }
        }
        self.shape_model(out, &at, yaw);
    }

    /// Whether this belt draws Mk studs when near the camera (1 in `BELT_EVERY` flat belts, or any underpass, lift or Power Belt).
    pub(super) fn has_studs(&self) -> bool {
        matches!(self.shape, Shape::Entry | Shape::Exit | Shape::Lift | Shape::Drop | Shape::Power)
            || (self.shape == Shape::Flat
                && self.curve_from.is_none()
                && (self.pos.x + self.pos.z).rem_euclid(tier_mark::BELT_EVERY) == 0)
    }

    /// Near-camera Mk studs for this belt (flat rail studs, underpass hood studs, lift spine studs, or Power Belt left rail).
    pub(super) fn write_studs(&self, out: &mut Vec<f32>, rel: Vec3) {
        if !self.has_studs() {
            return;
        }
        let base = rel - Vec3::new(0.0, 0.5, 0.0);
        let is_hood = matches!(self.shape, Shape::Entry | Shape::Exit);
        if !tier_mark::near(if is_hood { base } else { rel }) {
            return;
        }
        const DIR_SC: [(f32, f32); 4] = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)];
        let yaw = self.dir as f32 * FRAC_PI_2;
        let (s, c) = DIR_SC[self.dir as usize & 3];
        let at = |x: f32, y: f32, z: f32| base + Vec3::new((c * x - s * z) as f64, y as f64, (s * x + c * z) as f64);
        let (paint, d) = ([tex::paint(self.tier); 3], tier_mark::DEPTH);
        match self.shape {
            Shape::Flat => {
                for (side, o) in
                    [-0.46, 0.46].into_iter().flat_map(|s| tier_mark::offsets(self.tier).map(move |o| (s, o)))
                {
                    push_box(out, at(side, 0.26 + d / 2.0, o), yaw, [0.1, d, tier_mark::STUD], 0.0, paint, false);
                }
            }
            Shape::Power => {
                for o in tier_mark::offsets(self.tier) {
                    push_box(out, at(-0.46, 0.26 + d / 2.0, o), yaw, [0.1, d, tier_mark::STUD], 0.0, paint, false);
                }
            }
            Shape::Entry | Shape::Exit => {
                let z = if self.shape == Shape::Entry { -0.25 } else { 0.25 };
                let stud = [tier_mark::STUD, d, tier_mark::STUD];
                for o in tier_mark::offsets(self.tier) {
                    push_box(out, at(o, 0.67 + d / 2.0, z), yaw, stud, 0.0, paint, false);
                }
            }
            Shape::Lift | Shape::Drop => {
                let z = if self.shape == Shape::Lift { -0.44 - d / 2.0 } else { 0.44 + d / 2.0 };
                let stud = [tier_mark::STUD, tier_mark::STUD, d];
                for o in tier_mark::offsets(self.tier) {
                    push_box(out, at(o, 0.5, z), yaw, stud, 0.0, paint, false);
                }
            }
            _ => {}
        }
    }

    /// Riding items on this belt, at camera-relative cell centre `rel`.
    pub(super) fn write_items(&self, out: &mut Vec<f32>, rel: Vec3) {
        if self.items.is_empty() {
            return;
        }
        let base = rel - Vec3::new(0.0, 0.5, 0.0);
        let yaw = self.dir as f32 * FRAC_PI_2;
        let near = rel.x * rel.x + rel.y * rel.y + rel.z * rel.z <= ITEM_DETAIL_RANGE * ITEM_DETAIL_RANGE;
        let straight_flat = self.shape == Shape::Flat && self.curve_from.is_none();
        let dir = super::DIRS[self.dir as usize];
        for it in &self.items {
            if !straight_flat && !self.shows(it.p) {
                continue;
            }
            let Some(def) = item::def(it.item) else { continue };
            let (x, y, z) = if straight_flat {
                let t = it.p - 0.5;
                (dir.x as f32 * t, 0.0, dir.z as f32 * t)
            } else {
                self.item_at(it.p)
            };
            let unit = ride_unit(it.item);
            let size = def.size.map(|s| s * unit);
            let pos = base + Vec3::new(x as f64, (y + BELT_HEIGHT + size[1] * 0.5) as f64, z as f64);
            // Only near the camera: a modelled item is many boxes, and far belts hold thousands of them.
            if !near || !push_item_model(out, it.item, pos, yaw, unit as f64) {
                push_box(out, pos, yaw, size, 0.0, def.tex, false);
            }
        }
    }
}
